// ambre-toile/src/ui/a11y.rs
// ============================================================================
// What a screen reader hears of the board (`ambre-spec-accessibility.md`,
// `CHROME-023`). The focused unit of a board is its selection: one element
// is announced by its kind and its text, several by their count.
//
// Pure text -- host-tested, no `cfg(wasm32)`, no DOM. The view writes the
// result into the shared live region.
// ============================================================================

use crate::message::{DisplayElement, DisplayGeom, ElementKind, ShapeKind};
use ambre_bus::DocType;
use ambre_core::Validated;
use ambre_core::id::{Element, Id};
use ambre_core::index::Len;

/// The longest text an announcement carries. A sticky holding a page of notes
/// is announced by its start, not read whole on every click.
const TEXT_LIMIT: Len<ambre_core::Char> = Len::<ambre_core::Char>::new(120);

/// The announcement for `selection`, given the display data of its elements.
/// One element whose data has not arrived yet is not announced: the data
/// follows within a round trip, and the view announces then.
#[must_use]
pub fn selection_announcement(
    selection: &[Id<Element>],
    data: &[DisplayElement],
) -> Option<String> {
    match selection {
        [] => Some(ambre_commands::tr!("Nothing selected", "Aucune s\u{e9}lection").to_owned()),
        [id] => data.iter().find(|e| e.id == *id).map(element_announcement),
        many => Some(ambre_commands::trf!(
            "{} elements selected",
            "{} \u{e9}l\u{e9}ments s\u{e9}lectionn\u{e9}s",
            many.len()
        )),
    }
}

/// One element: its kind, its text when it carries one, and its lock.
fn element_announcement(element: &DisplayElement) -> String {
    let mut out = kind_name(element).to_owned();
    if let Some(text) = element_text(&element.geom).filter(|t| !t.trim().is_empty()) {
        out.push_str(", ");
        out.extend(text.trim().chars().take(TEXT_LIMIT.to_usize()));
    }
    if element.locked == crate::message::LockState::Locked {
        out.push_str(ambre_commands::tr!(", locked", ", verrouill\u{e9}"));
    }
    out
}

fn kind_name(element: &DisplayElement) -> &'static str {
    match element.kind {
        ElementKind::Sticky => ambre_commands::tr!("Sticky note", "Note adh\u{e9}sive"),
        ElementKind::Shape(ShapeKind::Rect) => ambre_commands::tr!("Rectangle", "Rectangle"),
        ElementKind::Shape(ShapeKind::Ellipse) => ambre_commands::tr!("Ellipse", "Ellipse"),
        ElementKind::Shape(ShapeKind::Triangle) => ambre_commands::tr!("Triangle", "Triangle"),
        ElementKind::Shape(ShapeKind::Line) => ambre_commands::tr!("Line", "Ligne"),
        ElementKind::Shape(ShapeKind::Path) => ambre_commands::tr!("Path", "Trac\u{e9}"),
        ElementKind::Text => ambre_commands::tr!("Text", "Texte"),
        ElementKind::Image => ambre_commands::tr!("Image", "Image"),
        ElementKind::Frame => ambre_commands::tr!("Frame", "Cadre"),
        ElementKind::Group => ambre_commands::tr!("Group", "Groupe"),
        ElementKind::Drawing => ambre_commands::tr!("Drawing", "Dessin"),
        ElementKind::Embed => ambre_commands::tr!("Web page", "Page web"),
        ElementKind::DocEmbed => match element.geom {
            DisplayGeom::DocEmbed {
                doc_type: DocType::Trame,
                ..
            } => ambre_commands::tr!("Embedded spreadsheet", "Classeur int\u{e9}gr\u{e9}"),
            DisplayGeom::DocEmbed {
                doc_type: DocType::Toile,
                ..
            } => ambre_commands::tr!("Embedded whiteboard", "Tableau blanc int\u{e9}gr\u{e9}"),
            _ => ambre_commands::tr!("Embedded document", "Document int\u{e9}gr\u{e9}"),
        },
    }
}

/// The text a reader is owed: a note's or a text's body, a frame's title, a
/// web page's address. The other kinds carry none.
fn element_text(geom: &DisplayGeom) -> Option<&str> {
    match geom {
        DisplayGeom::Sticky(s) | DisplayGeom::Text(s) | DisplayGeom::Frame(s) => Some(s),
        DisplayGeom::Embed(url) => url.as_ref().map(Validated::as_str),
        _ => None,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "a11y_tests.rs"]
mod tests;
