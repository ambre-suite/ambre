//! What the pivot table section of the context panel says.

use ambre_commands::{tr, trf, trn};
use ambre_core::{Cells, Count};

use super::chart_panel::Named;
use super::data_forms::a1;
use super::pivot_form_state::DATE_PARTS;
use crate::message::{
    CellRect, ColumnHolds, PivotBlocker, PivotFigure, PivotPart, PivotStanding, PivotView,
    SortOrder,
};

/// The figures a column gives, in the order of the list.
impl Named for PivotFigure {
    const ALL: &'static [Self] = &[
        Self::Sum,
        Self::Count,
        Self::Average,
        Self::Smallest,
        Self::Largest,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Sum => tr!(ctxt = "pivot", "Sum"),
            Self::Count => tr!(ctxt = "pivot", "Count"),
            Self::Average => tr!(ctxt = "pivot", "Average"),
            Self::Smallest => tr!(ctxt = "pivot", "Smallest"),
            Self::Largest => tr!(ctxt = "pivot", "Largest"),
        }
    }
}

impl Named for PivotPart {
    const ALL: &'static [Self] = &DATE_PARTS;

    fn name(self) -> &'static str {
        match self {
            Self::Month => tr!(ctxt = "pivot", "Month"),
            Self::Quarter => tr!(ctxt = "pivot", "Quarter"),
            Self::Year => tr!(ctxt = "pivot", "Year"),
            Self::Day | Self::Whole => tr!(ctxt = "pivot", "Each date"),
        }
    }
}

/// The two orders of a field, as its column reads.
#[must_use]
pub fn orders(holds: ColumnHolds) -> [(SortOrder, &'static str); 2] {
    let (up, down) = match holds {
        ColumnHolds::Texts => (tr!("A to Z"), tr!("Z to A")),
        ColumnHolds::Numbers => (tr!("Smallest first"), tr!("Largest first")),
        ColumnHolds::Dates => (tr!("Oldest first"), tr!("Newest first")),
    };
    [(SortOrder::Ascending, up), (SortOrder::Descending, down)]
}

/// Why the table does not stand, and what brings it back. `None` while it
/// stands.
#[must_use]
pub fn stopped(standing: PivotStanding) -> Option<String> {
    Some(match standing {
        PivotStanding::Nowhere | PivotStanding::Over(_) => return None,
        PivotStanding::Blocked { at, by, needs } => {
            let (cell, needs) = (a1(CellRect::cell(at)), a1(needs));
            match by {
                PivotBlocker::FilledCell => trf!(
                    "{cell} is in the way. The table needs {needs}. Move that cell, or empty it, and the table comes back.",
                    cell = cell,
                    needs = needs
                ),
                PivotBlocker::MergedCells => trf!(
                    "The merged cells at {cell} are in the way. The table needs {needs}. Unmerge them, and the table comes back.",
                    cell = cell,
                    needs = needs
                ),
                PivotBlocker::OtherPivot => trf!(
                    "Another pivot table is in the way at {cell}. This one needs {needs}. Delete one of them, and the other comes back.",
                    cell = cell,
                    needs = needs
                ),
            }
        }
        PivotStanding::TooLarge => tr!(
            "The table asks for more cells than it may have. Take a column out of it, or filter one."
        )
        .to_owned(),
        PivotStanding::Circular => {
            tr!("The table would read its own cells. Give it another source.").to_owned()
        }
        PivotStanding::NoSource => {
            tr!("The cells it reads are gone. Give it another source.").to_owned()
        }
    })
}

/// The cell no figure could count, and how many come after it.
#[must_use]
pub fn left_out(cell: &str, more: Count<Cells>) -> String {
    if more == Count::ZERO {
        return trf!(
            "{cell} is a text. It is left out of the figures.",
            cell = cell
        );
    }
    trn!(
        "{cell} is a text. It is left out of the figures, with {count} more.",
        "{cell} is a text. It is left out of the figures, with {count} more.",
        more.get(),
        cell = cell
    )
}

/// Whether the table groups nothing and works no figure out.
#[must_use]
pub fn is_bare(table: &PivotView) -> bool {
    table.rows.is_empty() && table.across.is_empty() && table.values.is_empty()
}
