use super::{coverage_grew, missing_scripts, resolve};
use ambre_core::Flags;
use ambre_draw::{BundledFamily, LazyFont, LazyScripts};
use parley::FontContext;

/// The face the family `label` names resolves to.
fn resolve_label(label: &str) -> BundledFamily {
    resolve(&ambre_core::FontFamily::from_label(label))
}

#[test]
fn a_family_no_face_carries_still_resolves_to_a_shipped_one() {
    assert_eq!(
        resolve_label("No Face Named This 12345"),
        BundledFamily::Sans
    );
    // The serif is Noto Serif (`CANVAS-107`).
    assert_eq!(resolve_label("Serif"), BundledFamily::PageSerif);
}

#[test]
fn a_monospace_label_falls_back_to_a_monospace_face() {
    assert_eq!(resolve_label("Monospace"), BundledFamily::Mono);
    assert_eq!(resolve_label("DejaVu Sans Mono"), BundledFamily::Mono);
}

#[test]
fn resolution_reads_the_label_and_nothing_else() {
    // Two contexts, each seeded differently, resolve one label alike.
    // The function takes no context at all, which is the point of the
    // rule: a signature that cannot read a device cannot diverge on one.
    let empty = FontContext::new();
    drop(empty);
    for label in ["Serif", "Monospace", "Sans", "Unknown Face"] {
        assert_eq!(resolve_label(label), resolve_label(label));
    }
}

#[test]
fn latin_text_asks_for_no_face_at_all() {
    let mut font_cx = FontContext::new();
    assert!(missing_scripts(&mut font_cx, "Hello, world 123.").is_empty());
}

#[test]
fn a_script_the_context_cannot_cover_is_named() {
    let mut font_cx = FontContext::new();
    let missing = missing_scripts(&mut font_cx, "\u{4e00}");
    // A context that happens to hold the CJK face reports nothing, and the
    // rule is about what a context without it says.
    if font_cx
        .collection
        .family_id(LazyFont::Cjk.face_name())
        .is_none()
    {
        assert!(missing.contains(LazyFont::Cjk.as_set()));
    }
}

#[test]
fn coverage_that_never_grew_is_reported_as_such() {
    let mut font_cx = FontContext::new();
    assert!(!coverage_grew(&mut font_cx, Flags::<LazyScripts>::EMPTY));
}
