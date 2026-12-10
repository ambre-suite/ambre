//! What the paginator is allowed to measure on (`PROSE-107`, `PROSE-108`).
//!
//! A layout is a function of the text, the page box and the faces it was
//! measured on. The first two are shared through the CRDT and the third is
//! not, so two peers can break pages differently on one document.
//!
//! Family resolution is therefore pinned: `ambre-draw` maps a label to a
//! shipped face by the label alone, reading no context and no device. What is
//! left is script coverage, which a peer gains as it fetches faces, and
//! [`missing_scripts`] names what a measurement did not have. The context
//! itself is sealed in `ambre-draw` (`PROSE-114`), which every thread shares.

use ambre_core::Flags;
use ambre_draw::{BundledFamily, LazyScripts};
use parley::FontContext;

/// Resolve a family to the face the application ships.
///
/// The whole of family resolution for Prose (`PROSE-108`). It reads the family
/// and nothing else, so two peers resolve one family alike whatever faces their
/// contexts hold.
#[must_use]
pub fn resolve(family: &ambre_core::FontFamily) -> BundledFamily {
    ambre_draw::resolve_family(family)
}

/// The scripts this text asks for that `font_cx` cannot cover (`PROSE-110`).
///
/// The base faces cover Latin, Cyrillic and Greek, so an empty answer is the
/// ordinary case. A non-empty one means the text was shaped into tofu, and the
/// heights it measured are not what a peer holding the face would get.
#[must_use]
pub fn missing_scripts(font_cx: &mut FontContext, text: &str) -> Flags<LazyScripts> {
    let asked = LazyScripts::of_text(text);
    let mut missing = Flags::<LazyScripts>::EMPTY;
    for script in LazyScripts::iter(asked) {
        if font_cx.collection.family_id(script.face_name()).is_none() {
            missing.insert(script.as_set());
        }
    }
    missing
}

/// The page serif, when `families` asks for it and `font_cx` cannot cover
/// it yet (`PROSE-UI-286`).
///
/// A run set in the page serif before its face arrives shapes on the sans.
/// Its heights are then not the ones a peer holding the face measures. The
/// layout names the face as missing, and the arrival lays it out again
/// (`PROSE-111`), as it does for a script.
#[must_use]
pub fn missing_family(
    font_cx: &mut FontContext,
    mut families: impl Iterator<Item = BundledFamily>,
) -> Flags<LazyScripts> {
    let face = ambre_draw::LazyFont::PageSerif;
    if families.any(|family| family == BundledFamily::PageSerif)
        && font_cx.collection.family_id(face.face_name()).is_none()
    {
        face.as_set()
    } else {
        Flags::EMPTY
    }
}

/// Load the faces of the font file `face` into `font_cx`, sharing its bytes
/// (`CANVAS-097`).
///
/// Registration lives here with the two lookups above, so this module stays
/// the one place that touches a collection at all (`PROSE-107`).
pub fn register_faces(font_cx: &mut FontContext, face: &ambre_draw::FontFace) {
    ambre_draw::register_face(font_cx, face);
}

/// Whether `font_cx` now covers any script of `missing`.
///
/// A face registered since a layout was measured invalidates it whole
/// (`PROSE-111`): every block of that script re-shapes to different heights.
#[must_use]
pub fn coverage_grew(font_cx: &mut FontContext, missing: Flags<LazyScripts>) -> bool {
    LazyScripts::iter(missing)
        .any(|script| font_cx.collection.family_id(script.face_name()).is_some())
}

/// The faces the application ships, read from the workspace tree.
///
/// Tests only. A running peer receives the same bytes over the message bus,
/// fetched by the Main thread (`LogicCommand::LoadFonts`). The Logic thread
/// has no way of its own to read a file.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn shipped_faces() -> Vec<ambre_draw::FontFace> {
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    const FILES: [&str; 9] = [
        "NotoSans-Regular.ttf",
        "NotoSans-Bold.ttf",
        "NotoSans-Italic.ttf",
        "NotoSans-BoldItalic.ttf",
        "DejaVuSerif.ttf",
        "DejaVuSansMono.ttf",
        "NotoSerif-Regular.ttf",
        "NotoSerif-Bold.ttf",
        "NotoSerif-Italic.ttf",
    ];
    FILES
        .iter()
        .filter_map(|file| std::fs::read(format!("{DIR}{file}")).ok())
        .map(ambre_core::Payload::<ambre_core::FontBytes>::new)
        .map(ambre_draw::FontFace::new)
        .collect()
}

/// The unit tests of the `fonts` module.
#[cfg(test)]
#[path = "fonts_tests.rs"]
mod tests;
