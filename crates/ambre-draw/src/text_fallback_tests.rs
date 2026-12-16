use ambre_core::Payload;
use parley::{FontContext, LayoutContext, PositionedLayoutItem, StyleProperty};

use super::{BundledFamily, LazyFont, MetricStyle, register_face, sealed_font_context};
use crate::ParleyBrush;
use crate::face::FontFace;
use crate::shaping::text_builder;
use ambre_core::MetricFace;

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

/// The serif shapes on DejaVu Serif until Noto Serif arrives, then on
/// Noto Serif (`CANVAS-107`). A script outside its Latin
/// subset reaches DejaVu Serif. The serif label and the face name of
/// the page serif resolve to one family.
#[test]
fn the_serif_shapes_on_dejavu_serif_until_noto_serif_arrives() {
    let family = super::resolve_family(&ambre_core::FontFamily::Serif);
    assert_eq!(family, BundledFamily::PageSerif, "the serif is Noto Serif");
    // The advances tell the faces apart, where two faces may number Latin
    // alike.
    let width = |font_cx: &mut FontContext, family| {
        let mut layout_cx: LayoutContext<ParleyBrush> = LayoutContext::new();
        let mut builder = text_builder(&mut layout_cx, font_cx, "Wimbledon iiiijjj MMMM", family);
        builder.push_default(StyleProperty::FontSize(16.0));
        let mut layout = builder.build();
        layout.break_all_lines(None);
        layout.width()
    };
    let mut waiting = context_with_all(&[]);
    let before = width(&mut waiting, family);
    let dejavu = width(&mut waiting, BundledFamily::Serif);
    let sans = width(&mut waiting, BundledFamily::Sans);
    assert!(
        (before - dejavu).abs() < 0.01,
        "DejaVu Serif stands in: {before} against {dejavu}"
    );
    assert!(
        (before - sans).abs() > 1.0,
        "the sans does not: {before} against {sans}"
    );
    let mut arrived = context_with(LazyFont::PageSerif);
    assert!(
        arrived
            .collection
            .family_id(BundledFamily::PageSerif.face_name())
            .is_some(),
        "registered"
    );
    let after = glyphs(&mut arrived, "Dear members", family);
    assert!(!after.contains(&0), "the serif draws Latin");
    let serif = width(&mut arrived, family);
    assert!((serif - before).abs() > 1.0, "{serif} against {before}");
    let greek = glyphs(&mut arrived, "\u{3b1}\u{3b2}", family);
    assert!(
        !greek.is_empty() && !greek.contains(&0),
        "Greek reaches DejaVu Serif"
    );
}

/// A run at the medium weight in the sans shapes on the regular face
/// until the medium face arrives, then on that face (`CANVAS-106`). The
/// medium face joins the family of the sans, and the bold run keeps its
/// own face.
#[test]
fn the_medium_sans_shapes_on_the_regular_face_until_its_face_arrives() {
    use parley::style::FontWeight;
    let text = "Wimbledon iiiijjj MMMM";
    let width = |font_cx: &mut FontContext, weight: FontWeight| {
        let mut layout_cx: LayoutContext<ParleyBrush> = LayoutContext::new();
        let mut builder = text_builder(&mut layout_cx, font_cx, text, BundledFamily::Sans);
        builder.push_default(StyleProperty::FontSize(16.0));
        builder.push_default(StyleProperty::FontWeight(weight));
        let mut layout = builder.build();
        layout.break_all_lines(None);
        layout.width()
    };
    let mut waiting = context_with_all(&[]);
    assert!(!LazyFont::SansMedium.is_held(&mut waiting));
    let regular = width(&mut waiting, FontWeight::NORMAL);
    let bold = width(&mut waiting, FontWeight::BOLD);
    assert_eq!(
        width(&mut waiting, FontWeight::MEDIUM),
        regular,
        "the regular face stands in"
    );
    let mut arrived = context_with(LazyFont::SansMedium);
    assert!(LazyFont::SansMedium.is_held(&mut arrived), "held");
    let medium = width(&mut arrived, FontWeight::MEDIUM);
    assert!(
        (medium - regular).abs() > 0.5 && (medium - bold).abs() > 0.5,
        "{medium} against {regular} and {bold}"
    );
    assert_eq!(width(&mut arrived, FontWeight::NORMAL), regular);
    assert_eq!(width(&mut arrived, FontWeight::BOLD), bold);
    assert!(
        !glyphs(&mut arrived, text, BundledFamily::Sans).contains(&0),
        "the medium face draws Latin"
    );
}

/// A run in a metric family shapes on the sans until its face arrives,
/// then on the face itself (`CANVAS-103`). Each face registers under the
/// name the shaper asks for, in four styles.
#[test]
fn a_metric_family_shapes_on_the_sans_until_its_face_arrives() {
    let text = "Wimbledon iiiijjj MMMM";
    let width = |font_cx: &mut FontContext, family, bold: bool| {
        let mut layout_cx: LayoutContext<ParleyBrush> = LayoutContext::new();
        let mut builder = text_builder(&mut layout_cx, font_cx, text, family);
        builder.push_default(StyleProperty::FontSize(16.0));
        if bold {
            builder.push_default(StyleProperty::FontWeight(parley::FontWeight::BOLD));
        }
        let mut layout = builder.build();
        layout.break_all_lines(None);
        layout.width()
    };
    let mut waiting = context_with_all(&[]);
    for face in ambre_core::MetricFace::ALL {
        let family = BundledFamily::Metric(face);
        let before = glyphs(&mut waiting, text, family);
        assert_eq!(
            before,
            glyphs(&mut waiting, text, BundledFamily::Sans),
            "{face:?}"
        );
        let styles = MetricStyle::ALL.map(|style| LazyFont::Metric(face, style));
        let mut arrived = context_with_all(&styles);
        let id = arrived.collection.family_id(face.face_name());
        assert!(id.is_some(), "{face:?} registers under its name");
        let after = glyphs(&mut arrived, text, family);
        assert!(
            !after.is_empty() && !after.contains(&0),
            "{face:?} draws Latin"
        );
        let own = width(&mut arrived, family, false);
        let stand_in = width(&mut waiting, family, false);
        assert!(
            (own - stand_in).abs() > 1.0,
            "{face:?}: {own} against {stand_in}"
        );
        // The bold run takes the bold face, whose advances differ. The
        // monospace face keeps one advance in every style.
        if face != MetricFace::Cousine {
            let bold = width(&mut arrived, family, true);
            assert!(
                (bold - own).abs() > 0.5,
                "{face:?}: bold {bold} against {own}"
            );
        }
    }
}

/// A style of a metric face is held once its own file arrives, and each
/// style asks for its own file (`CANVAS-102`, `CANVAS-103`).
#[test]
fn a_metric_face_is_held_style_by_style() {
    let regular = LazyFont::Metric(MetricFace::Gelasio, MetricStyle::Regular);
    let mut font_cx = context_with(regular);
    assert!(regular.is_held(&mut font_cx));
    for style in [
        MetricStyle::Bold,
        MetricStyle::Italic,
        MetricStyle::BoldItalic,
    ] {
        let other = LazyFont::Metric(MetricFace::Gelasio, style);
        assert!(!other.is_held(&mut font_cx), "{style:?} is not held");
        assert_eq!(other.asset_urls().len(), 1, "{style:?}");
        assert_ne!(other.asset_urls(), regular.asset_urls(), "{style:?}");
    }
    let all = MetricStyle::ALL.map(|style| LazyFont::Metric(MetricFace::Gelasio, style));
    let mut font_cx = context_with_all(&all);
    assert!(all.iter().all(|face| face.is_held(&mut font_cx)));
    let tinos = LazyFont::Metric(MetricFace::Tinos, MetricStyle::Regular);
    assert!(!tinos.is_held(&mut font_cx), "another face is not held");
}

/// Every lazy face is fetched from a path on the origin that served the
/// application, and each file ships in the tree (`CANVAS-105`).
#[test]
fn every_lazy_face_is_a_path_on_the_own_origin() {
    for face in LazyFont::ALL {
        for url in face.asset_urls() {
            let path = url.as_str();
            assert!(path.starts_with("/fonts/"), "{face:?}: {path}");
            assert!(
                !path.contains("//") && !path.contains(':'),
                "{face:?}: {path}"
            );
            let file = path.trim_start_matches("/fonts/");
            assert!(
                std::path::Path::new(&format!("{DIR}{file}")).is_file(),
                "{path}"
            );
        }
    }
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
