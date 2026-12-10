use ambre_core::Payload;
use parley::{FontContext, LayoutContext, PositionedLayoutItem, StyleProperty};

use super::{BundledFamily, LazyFont, register_face, sealed_font_context};
use crate::ParleyBrush;
use crate::face::FontFace;
use crate::shaping::text_builder;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");

/// The base faces, as `ambre-canvas` fetches them at boot.
const BASE: [&str; 6] = [
    "NotoSans-Regular.ttf",
    "NotoSans-Bold.ttf",
    "NotoSans-Italic.ttf",
    "NotoSans-BoldItalic.ttf",
    "DejaVuSerif.ttf",
    "DejaVuSansMono.ttf",
];

pub(crate) fn read(file: &str) -> Payload<ambre_core::FontBytes> {
    let path = format!("{DIR}{file}");
    Payload::new(std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
}

/// A sealed context fed the base faces, then the faces of `lazy`, in
/// that order.
pub(crate) fn context_with_all(lazy: &[LazyFont]) -> FontContext {
    let mut font_cx = sealed_font_context();
    for file in BASE {
        register_face(&mut font_cx, &FontFace::new(read(file)));
    }
    for url in lazy.iter().flat_map(|script| script.asset_urls()) {
        register_face(
            &mut font_cx,
            &FontFace::new(read(url.as_str().trim_start_matches("/fonts/"))),
        );
    }
    font_cx
}

/// A sealed context fed the base faces, then the face of `lazy` alone.
fn context_with(lazy: LazyFont) -> FontContext {
    context_with_all(&[lazy])
}

/// The glyph ids `text` shapes to in `family`.
fn glyphs(font_cx: &mut FontContext, text: &str, family: BundledFamily) -> Vec<u32> {
    let mut layout_cx: LayoutContext<ParleyBrush> = LayoutContext::new();
    let mut builder = text_builder(&mut layout_cx, font_cx, text, family);
    builder.push_default(StyleProperty::FontSize(16.0));
    let mut layout = builder.build();
    layout.break_all_lines(None);
    let mut ids = Vec::new();
    for line in layout.lines() {
        for item in line.items() {
            if let PositionedLayoutItem::GlyphRun(run) = item {
                ids.extend(run.glyphs().map(|glyph| glyph.id));
            }
        }
    }
    ids
}

/// Shape each sample under each base family, and refuse a glyph 0.
fn assert_no_tofu(lazy: LazyFont, samples: &[&str]) {
    let mut font_cx = context_with(lazy);
    for family in [
        BundledFamily::Sans,
        BundledFamily::Serif,
        BundledFamily::Mono,
    ] {
        for text in samples {
            let ids = glyphs(&mut font_cx, text, family);
            assert!(!ids.is_empty(), "{lazy:?}: `{text}` shaped nothing");
            assert!(
                !ids.contains(&0),
                "{lazy:?}: `{text}` drew tofu under {}: {ids:?}",
                family.face_name()
            );
        }
    }
}

/// The page serif shapes on the sans until its face arrives, then on
/// itself, and a script outside its Latin subset still reaches the sans.
#[test]
fn the_page_serif_shapes_on_the_sans_until_its_face_arrives() {
    let mut waiting = context_with_all(&[]);
    let before = glyphs(&mut waiting, "Dear members", BundledFamily::PageSerif);
    let sans = glyphs(&mut waiting, "Dear members", BundledFamily::Sans);
    assert_eq!(before, sans, "the sans stands in");
    let mut arrived = context_with(LazyFont::PageSerif);
    assert!(
        arrived
            .collection
            .family_id(BundledFamily::PageSerif.face_name())
            .is_some(),
        "registered"
    );
    let after = glyphs(&mut arrived, "Dear members", BundledFamily::PageSerif);
    assert!(!after.contains(&0), "the serif draws Latin");
    // Both Noto faces number Latin alike, so the advances tell them
    // apart.
    let width = |font_cx: &mut FontContext, family| {
        let mut layout_cx: LayoutContext<ParleyBrush> = LayoutContext::new();
        let mut builder = text_builder(&mut layout_cx, font_cx, "Wimbledon iiiijjj MMMM", family);
        builder.push_default(StyleProperty::FontSize(16.0));
        let mut layout = builder.build();
        layout.break_all_lines(None);
        layout.width()
    };
    let serif = width(&mut arrived, BundledFamily::PageSerif);
    let stand_in = width(&mut waiting, BundledFamily::PageSerif);
    assert!((serif - stand_in).abs() > 1.0, "{serif} against {stand_in}");
    let greek = glyphs(&mut arrived, "\u{3b1}\u{3b2}", BundledFamily::PageSerif);
    assert!(
        !greek.is_empty() && !greek.contains(&0),
        "Greek reaches the sans"
    );
}

#[test]
fn arabic_falls_back_to_its_face_under_every_base_family() {
    assert_no_tofu(
        LazyFont::Arabic,
        &[
            "\u{645}\u{631}\u{62d}\u{628}\u{627}",
            "ok \u{633}\u{644}\u{627}\u{645}",
        ],
    );
}

#[test]
fn devanagari_falls_back_to_its_face_under_every_base_family() {
    assert_no_tofu(
        LazyFont::Devanagari,
        &[
            "\u{928}\u{92e}\u{938}\u{94d}\u{924}\u{947}",
            "ok \u{939}\u{93f}\u{928}\u{94d}\u{926}\u{940}",
        ],
    );
}

#[test]
fn cjk_falls_back_to_its_face_under_every_base_family() {
    assert_no_tofu(
        LazyFont::Cjk,
        &[
            "\u{4e2d}\u{6587}",
            "\u{304b}\u{306a}\u{30ab}\u{30ca}",
            "ok \u{6f22}\u{5b57}\u{3002}",
            "\u{300c}\u{3002}\u{300d}",
        ],
    );
}

#[test]
fn emoji_falls_back_to_its_face_under_every_base_family() {
    assert_no_tofu(
        LazyFont::Emoji,
        &[
            "\u{1F44D}",
            "ok \u{1F44D}",
            "\u{2764}",
            "\u{2B50}",
            "\u{1F1EB}\u{1F1F7}",
        ],
    );
}

/// The faces that answer the common script, in the order the table
/// holds them, by the lazy script each one serves.
fn common_fallbacks(font_cx: &mut FontContext) -> Vec<LazyFont> {
    let key = parley::fontique::FallbackKey::new(super::COMMON_SCRIPT, None);
    let ids: Vec<_> = font_cx.collection.fallback_families(key).collect();
    ids.into_iter()
        .filter_map(|id| {
            LazyFont::ALL
                .into_iter()
                .find(|script| font_cx.collection.family_id(script.face_name()) == Some(id))
        })
        .collect()
}

/// Two peers that fetched the CJK and emoji faces in either order hold
/// one fallback table (`CANVAS-089`).
///
/// Both faces answer the common script. A table in order of arrival would
/// shape a symbol both faces draw on a different face per peer. The two
/// peers would then paginate apart.
#[test]
fn the_order_of_arrival_leaves_the_fallback_table_unchanged() {
    let mut cjk_first = context_with_all(&[LazyFont::Cjk, LazyFont::Emoji]);
    let mut emoji_first = context_with_all(&[LazyFont::Emoji, LazyFont::Cjk]);
    let expected = vec![LazyFont::Emoji, LazyFont::Cjk];
    assert_eq!(common_fallbacks(&mut cjk_first), expected);
    assert_eq!(common_fallbacks(&mut emoji_first), expected);

    // A face delivered twice is named once.
    let mut twice = context_with_all(&[LazyFont::Cjk, LazyFont::Cjk]);
    assert_eq!(common_fallbacks(&mut twice), vec![LazyFont::Cjk]);
}
