//! What the view knows of the defined names, pure for the host tier
//! (`features/ambre-spec-trame-named-ranges.md` section 4).

use ambre_core::id::{Id, Sheet};
use ambre_core::{Count, Validated};

use super::data_forms::a1;
use super::typed_range::typed_range;
use crate::CellRect;
use crate::message::{DefinedName, Formulas, NameEntry, TrameEvent};

/// The names the Logic thread last listed, and the last count it answered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NameList {
    pub names: std::sync::Arc<[NameEntry]>,
    pub uses: Option<(Validated<DefinedName>, Count<Formulas>)>,
}

impl NameList {
    /// Keep what `event` says of the names. True when it was of them.
    pub fn absorb(&mut self, event: &TrameEvent) -> bool {
        match event {
            TrameEvent::Names(names) => self.names = names.clone(),
            TrameEvent::NameUses { name, formulas } => {
                self.uses = Some((name.clone(), *formulas));
            }
            _ => return false,
        }
        true
    }

    /// The name that covers exactly the cells `shown` writes on `sheet`, or
    /// `shown` itself: what the name box reads (`TRAME-UI-311`).
    pub fn label(&self, sheet: &Id<Sheet>, shown: &str) -> String {
        self.names
            .iter()
            .find(|entry| {
                entry
                    .place
                    .as_ref()
                    .is_some_and(|p| p.sheet == *sheet && a1(p.range) == shown)
            })
            .map_or_else(|| shown.to_owned(), |entry| entry.name.as_str().to_owned())
    }

    /// Whether a name covers a cell of `selection` on `sheet`.
    pub fn meets(&self, sheet: &Id<Sheet>, selection: CellRect) -> bool {
        self.names
            .iter()
            .filter_map(|entry| entry.place.as_ref())
            .any(|p| p.sheet == *sheet && p.range.overlaps(selection))
    }
}

/// The name `text` spells, or `None` when no formula would read it as one. A
/// space, a leading digit, a reference such as `A1` or a boolean is none. The
/// Logic thread has the last word (`TRAME-155`).
pub fn typed_name(text: &str) -> Option<Validated<DefinedName>> {
    let text = text.trim();
    let taken = typed_range(text).is_some()
        || text.eq_ignore_ascii_case("true")
        || text.eq_ignore_ascii_case("false");
    (!taken)
        .then(|| Validated::<DefinedName>::parse(text).ok())
        .flatten()
}

#[cfg(test)]
#[path = "names_tests.rs"]
pub(super) mod tests;
