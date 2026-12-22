// ambre-trame/src/ui/cell_list.rs
// ============================================================================
// The dropdown of a list cell: what it shows and what a pick sends. Pure, so
// the host tier reads it.
//
// The view raises the intent at the bottom-left corner of the active cell.
// The chrome asks the Logic thread for the values and keeps its answer here.
// A pick turns into one cell write, so the dropdown builds no command of its
// own (`TRAME-UI-264`).
// ============================================================================

use ambre_bus::CellPos;
use ambre_core::{Css, Point, Px};

use crate::logic::document::columns::col_to_alpha;
use crate::message::{TrameCommand, TrameEvent};

/// The values of the open list, and the cell they write to.
#[derive(Clone, Debug, PartialEq)]
pub struct ListValues {
    /// The cell the values write to.
    pub cell: CellPos,
    /// The values the rule offers, in its order.
    pub values: Vec<String>,
    /// What the cell shows now. The value equal to it is marked.
    pub current: String,
}

/// Whether the dropdown of a list cell is open, and what it shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum CellList {
    /// No dropdown.
    #[default]
    Closed,
    /// The values were asked; the dropdown opens on the answer.
    Asked {
        /// The top-left of the dropdown on the page.
        at: Point<Px<Css>>,
    },
    /// The dropdown shows the values.
    Shown {
        /// The top-left of the dropdown on the page.
        at: Point<Px<Css>>,
        /// The values and the cell.
        list: ListValues,
    },
}

impl CellList {
    /// Ask for the values: the dropdown opens at `at` when they come, and
    /// the command to send is returned.
    pub fn ask(&mut self, at: Point<Px<Css>>) -> TrameCommand {
        *self = Self::Asked { at };
        TrameCommand::RequestCellList
    }

    /// Take the answer of the Logic thread. An empty list closes the
    /// dropdown: no list rule covers the cell any more. True when the event
    /// was the answer.
    pub fn absorb(&mut self, te: &TrameEvent) -> bool {
        let TrameEvent::CellList {
            row,
            col,
            values,
            current,
        } = te
        else {
            return false;
        };
        let at = match self {
            Self::Asked { at } | Self::Shown { at, .. } => *at,
            Self::Closed => return true,
        };
        *self = if values.is_empty() {
            Self::Closed
        } else {
            Self::Shown {
                at,
                list: ListValues {
                    cell: CellPos::new(*row, *col),
                    values: values.clone(),
                    current: current.clone(),
                },
            }
        };
        true
    }

    /// The values shown, if the dropdown is open.
    pub fn shown(&self) -> Option<&ListValues> {
        match self {
            Self::Shown { list, .. } => Some(list),
            Self::Closed | Self::Asked { .. } => None,
        }
    }

    /// The top-left of the dropdown on the page, while it shows.
    pub fn at(&self) -> Option<Point<Px<Css>>> {
        match self {
            Self::Shown { at, .. } => Some(*at),
            Self::Closed | Self::Asked { .. } => None,
        }
    }

    /// Close the dropdown and return the write of the value at `index`. The
    /// write is one batch of one cell, so one undo takes it back. `None`
    /// when no value sits there.
    pub fn pick(&mut self, index: usize) -> Option<TrameCommand> {
        let command = self.shown().and_then(|list| {
            let value = list.values.get(index)?;
            Some(TrameCommand::SetCellsBatch {
                cells: vec![(list.cell, value.clone())],
            })
        });
        *self = Self::Closed;
        command
    }
}

impl ListValues {
    /// The name of the cell, as the head of the phone sheet shows it: `C2`.
    pub fn cell_name(&self) -> String {
        format!("{}{}", col_to_alpha(self.cell.col), self.cell.row.get() + 1)
    }
}

#[cfg(test)]
#[path = "cell_list_tests.rs"]
mod tests;
