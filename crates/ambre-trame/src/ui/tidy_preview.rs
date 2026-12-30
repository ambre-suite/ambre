//! What a tool of `trame-tidy` shows over the cells: the rows that would go,
//! and the parts a split would write (`TRAME-UI-416`, `TRAME-UI-417`).

use ambre_core::index::Pos;

use crate::logic::hash::{HashMap, HashSet};
use crate::message::{CellPos, CellRect, PartOver, Row, TidyView};

/// The last answer of the tool, laid out by cell.
#[derive(Clone, Default)]
pub struct Preview {
    range: Option<CellRect>,
    gone: HashSet<Pos<Row>>,
    parts: HashMap<CellPos, (String, PartOver)>,
}

/// How one cell looks while the tool shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look<'a> {
    /// It goes with its row.
    Gone,
    /// It takes this part.
    Part(&'a str, PartOver),
}

impl Preview {
    /// The cells of `view`, none of them once the tool is closed.
    pub fn of(view: Option<&TidyView>) -> Self {
        match view {
            None => Self::default(),
            Some(TidyView::Duplicates(view)) => Self {
                range: Some(view.range),
                gone: view.gone.iter().copied().collect(),
                parts: HashMap::default(),
            },
            Some(TidyView::Split(view)) => Self {
                parts: view
                    .parts
                    .iter()
                    .map(|part| (part.at, (part.text.clone(), part.over)))
                    .collect(),
                ..Self::default()
            },
        }
    }

    /// How the cell at `at` looks, `None` for one the tool leaves.
    pub fn look(&self, at: CellPos) -> Option<Look<'_>> {
        if self.gone.contains(&at.row) && self.range.is_some_and(|range| range.contains(at)) {
            return Some(Look::Gone);
        }
        let (text, over) = self.parts.get(&at)?;
        Some(Look::Part(text, *over))
    }
}
