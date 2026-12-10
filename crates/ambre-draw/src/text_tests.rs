use ambre_core::FontFamily;

use ambre_core::Flags;

use super::{BundledFamily, LazyFont, LazyScripts, resolve_family, sealed_font_context};

fn resolve_label(label: &str) -> BundledFamily {
    resolve_family(&FontFamily::from_label(label))
}

#[test]
fn a_face_name_resolves_to_itself() {
    for family in [
        BundledFamily::Sans,
        BundledFamily::Serif,
        BundledFamily::Mono,
        BundledFamily::PageSerif,
    ] {
        assert_eq!(resolve_label(family.face_name()), family);
    }
}

#[test]
fn an_unknown_label_lands_on_the_shipped_sans() {
    assert_eq!(resolve_label("Comic Sans MS"), BundledFamily::Sans);
    assert_eq!(resolve_family(&FontFamily::default()), BundledFamily::Sans);
}

#[test]
fn the_toolbar_labels_reach_their_face() {
    assert_eq!(resolve_label("Serif"), BundledFamily::Serif);
    assert_eq!(resolve_label("Monospace"), BundledFamily::Mono);
    assert_eq!(resolve_label("Sans"), BundledFamily::Sans);
}

#[test]
fn latin_and_punctuation_ask_for_no_face() {
    let set = LazyScripts::of_text("Hello, world -- 123 (ok)? Grec: alpha.");
    assert!(set.is_empty());
}

#[test]
fn a_script_outside_the_base_faces_is_named() {
    let set = LazyScripts::of_text("hello");
    assert!(set.is_empty());
    let cjk = LazyScripts::of_text("\u{4e00}");
    assert!(cjk.contains(LazyFont::Cjk.as_set()));
    assert!(!cjk.contains(LazyFont::Arabic.as_set()));
}

#[test]
fn a_set_reports_its_scripts_in_one_order() {
    let mut set = Flags::<LazyScripts>::EMPTY;
    set.insert(LazyFont::Emoji.as_set());
    set.insert(LazyFont::Cjk.as_set());
    let seen: Vec<LazyFont> = LazyScripts::iter(set).collect();
    assert_eq!(seen, vec![LazyFont::Cjk, LazyFont::Emoji]);
    assert_eq!(format!("{set:?}"), "ScriptSet(9)");
}

#[test]
fn a_difference_drops_what_the_other_holds() {
    let asked = LazyScripts::of_text("\u{4e00}\u{0627}");
    let held = LazyFont::Cjk.as_set();
    let missing = asked.without(held);
    assert!(missing.contains(LazyFont::Arabic.as_set()));
    assert!(!missing.contains(LazyFont::Cjk.as_set()));
}

/// A sealed context holds nothing the machine happens to carry
/// (`PROSE-114`, `PDF-007`, `CANVAS-069`).
///
/// The families below ship with common desktop distributions and none is
/// one of Ambre's own faces. A default context finds them where they exist,
/// so a sealed one finding none is the ban holding.
#[test]
fn a_sealed_context_discovers_no_face_of_the_machine() {
    let mut sealed = sealed_font_context();
    for family in [
        "DejaVu Sans",
        "Liberation Sans",
        "FreeSans",
        "Bitstream Charter",
        "IPAGothic",
        "Arial",
        "Helvetica",
    ] {
        assert!(
            sealed.collection.family_id(family).is_none(),
            "a sealed context found `{family}`"
        );
    }
}
