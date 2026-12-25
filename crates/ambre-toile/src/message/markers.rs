//! The marker of each item of the lists of a body.

use ambre_core::index::Pos;
use ambre_core::{Char, Count, NarrowCount, Ordinal, OrdinalKind, bullet_at};

use super::{Body, ListKind};

/// The place of an item among the items of its list, from one.
enum ListOrdinal {}

impl OrdinalKind for ListOrdinal {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ListOrdinal");
}

/// The lists an item sits inside.
enum ListDepth {}

impl NarrowCount for ListDepth {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ListDepth");
}

/// The marker of each item of `body`, with the first letter of its paragraph
/// (`TOILE-UI-506`). The count of a level goes on across the items inside it.
/// It starts again after an item further out, after another kind of marker,
/// and after a paragraph outside the list.
#[must_use]
pub fn list_markers(body: &Body) -> Vec<(Pos<Char>, String)> {
    // The kind and the count of each open level, outermost first.
    let mut open: Vec<Option<(ListKind, Ordinal<ListOrdinal>)>> = Vec::new();
    let mut found = Vec::new();
    if body.has_no_paragraph_look() {
        return found;
    }
    for (span, _, look) in body.paragraphs() {
        let Some(item) = look.list else {
            open.clear();
            continue;
        };
        open.resize(usize::from(item.level.get()) + 1, None);
        let Some(count) = open.last_mut() else {
            continue;
        };
        let number = match count {
            Some((kind, number)) if *kind == item.kind => {
                Ordinal::new(number.get().saturating_add(1)).unwrap_or(*number)
            }
            _ => Ordinal::FIRST,
        };
        *count = Some((item.kind, number));
        let text = match item.kind {
            ListKind::Bullet => {
                bullet_at(Count::<ListDepth>::new(u32::from(item.level.get()))).to_string()
            }
            ListKind::Ordered(style) => format!("{}.", style.spell(number)),
        };
        found.push((span.start, text));
    }
    found
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "markers_tests.rs"]
mod tests;
