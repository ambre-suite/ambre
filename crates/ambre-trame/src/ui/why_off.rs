//! Why a command of the sheet cannot run on the selection as it stands
//! (`ambre-spec-shell.md` section 2, a command that is off).
//!
//! The panel, the menus, the palette and the bar over a range ask here, with
//! the [`Place`] the view last published. A chord asks nothing first, so the
//! Logic thread answers it with a refusal (`TRAME-435`).

use ambre_commands::{TitleWords, words};
use ambre_core::index::Len;
use ambre_core::{Commands, StaticKey};

use super::commands as c;
use crate::message::{FrozenPane, Merge};
use crate::ui::grid::MenuLink;
use crate::{Col, Row};

const NO_TWO_CELLS: TitleWords = words!("Select two cells or more first");
const NO_TWO_COLUMNS: TitleWords = words!("Select cells of two columns or more first");
const NO_TWO_ROWS: TitleWords = words!("Select cells of two rows or more first");
const NO_MERGE: TitleWords = words!("Select a merged cell first");
const NO_LINK: TitleWords = words!("The cell holds no link");
const NO_WEB_ADDRESS: TitleWords = words!("The link of the cell opens no page");
const NO_STORED_LINK: TitleWords = words!("The link of the cell is its text");
const NO_FROZEN: TitleWords = words!("No row or column is frozen");
const NO_CHART: TitleWords = words!("The sheet holds no chart");
const NO_OTHER_OBJECT: TitleWords = words!("Nothing else floats over the sheet");
const NO_CHART_CELLS: TitleWords = words!("The cells of the chart are gone");
const NO_SELECTED_CHART: TitleWords = words!("Select a chart first");
const NO_OBJECT: TitleWords = words!("The sheet holds no chart and no picture");
const NO_PICTURE: TitleWords = words!("The sheet holds no picture");
const NO_SELECTED_PICTURE: TitleWords = words!("Select a picture first");

/// How the charts of a sheet stand, or its pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The sheet holds none.
    None,
    /// It holds some, and none is selected.
    Loose,
    /// One is selected, and no other object floats over the cells.
    Lone,
    /// One of several objects is selected.
    Selected,
}

/// Whether the cells the selected chart reads still stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartCells {
    Standing,
    Gone,
}

/// What the commands of the sheet depend on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The rows of the rectangle a merge joins. A whole column has them all.
    pub rows: Len<Row>,
    /// Its columns.
    pub cols: Len<Col>,
    /// The rows of the box around every rectangle, which a sort orders.
    pub sorted: Len<Row>,
    /// Whether the active cell is part of a merged block.
    pub merged: Merge,
    /// What the link of the active cell allows.
    pub link: MenuLink,
    pub frozen: FrozenPane,
    pub charts: Standing,
    pub pictures: Standing,
    pub chart_cells: ChartCells,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            rows: Len::ONE,
            cols: Len::ONE,
            sorted: Len::ONE,
            merged: Merge::Single,
            link: MenuLink::None,
            frozen: FrozenPane::NONE,
            charts: Standing::None,
            pictures: Standing::None,
            chart_cells: ChartCells::Standing,
        }
    }
}

impl Place {
    /// Why `id` cannot run here, and `None` for a command that runs.
    #[must_use]
    pub fn why_off(self, id: StaticKey<Commands>) -> Option<TitleWords> {
        let lone_row = self.rows == Len::ONE;
        let lone_col = self.cols == Len::ONE;
        match id {
            c::MERGE => (lone_row && lone_col).then_some(NO_TWO_CELLS),
            c::MERGE_ACROSS => lone_col.then_some(NO_TWO_COLUMNS),
            c::MERGE_DOWN => lone_row.then_some(NO_TWO_ROWS),
            // The view holds the merges in view alone, so a range stays on
            // and the engine answers for it.
            c::UNMERGE => {
                (lone_row && lone_col && self.merged == Merge::Single).then_some(NO_MERGE)
            }
            c::SORT_RANGE_ASC | c::SORT_RANGE_DESC => {
                (self.sorted == Len::ONE).then_some(NO_TWO_ROWS)
            }
            c::OPEN_LINK => match self.link {
                MenuLink::None => Some(NO_LINK),
                MenuLink::Unopenable => Some(NO_WEB_ADDRESS),
                MenuLink::Shown | MenuLink::Stored => None,
            },
            c::REMOVE_LINK => match self.link {
                MenuLink::None => Some(NO_LINK),
                MenuLink::Shown => Some(NO_STORED_LINK),
                MenuLink::Unopenable | MenuLink::Stored => None,
            },
            c::UNFREEZE => self.frozen.is_none().then_some(NO_FROZEN),
            c::NEXT_CHART => match (self.charts, self.pictures) {
                (Standing::None, Standing::None) => Some(NO_OBJECT),
                (Standing::Lone, _) | (_, Standing::Lone) => Some(NO_OTHER_OBJECT),
                _ => None,
            },
            c::DUPLICATE_PICTURE | c::DELETE_PICTURE => match self.pictures {
                Standing::None => Some(NO_PICTURE),
                Standing::Loose => Some(NO_SELECTED_PICTURE),
                Standing::Lone | Standing::Selected => None,
            },
            c::PICTURE_FRONT | c::PICTURE_BACK => match self.pictures {
                Standing::None => Some(NO_PICTURE),
                Standing::Loose => Some(NO_SELECTED_PICTURE),
                Standing::Lone => Some(NO_OTHER_OBJECT),
                Standing::Selected => None,
            },
            c::DUPLICATE_CHART
            | c::DELETE_CHART
            | c::COPY_CHART_PICTURE
            | c::SAVE_CHART_PICTURE
            | c::SWITCH_CHART => match self.charts {
                Standing::None => Some(NO_CHART),
                Standing::Loose => Some(NO_SELECTED_CHART),
                Standing::Lone | Standing::Selected => (id == c::SWITCH_CHART
                    && self.chart_cells == ChartCells::Gone)
                    .then_some(NO_CHART_CELLS),
            },
            // A lone chart is at both ends of the stack.
            c::CHART_FRONT | c::CHART_BACK => match self.charts {
                Standing::None => Some(NO_CHART),
                Standing::Loose => Some(NO_SELECTED_CHART),
                Standing::Lone => Some(NO_OTHER_OBJECT),
                Standing::Selected => None,
            },
            _ => None,
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "why_off_tests.rs"]
mod tests;
