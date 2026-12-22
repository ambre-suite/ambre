//! A selection of cells as the commands of a table read it. It is a rectangle
//! of the grid, grown to hold each merged region it touches. It is then cut
//! into the cells and the regions it holds
//! (`features/ambre-spec-prose-table-configuration.md section 3`).

use ambre_bus::app::grid::{CellPos, CellRect, Col};
use ambre_core::index::Len;
use loro::{LoroTree, TreeID};

use super::tables::{Grid, surviving_regions};
use crate::logic::document;
use crate::message::ProseRefusal;

/// A rectangle of cells resolved against the grid.
pub(super) struct CellSelection {
    pub grid: Grid,
    /// The rectangle, grown to hold each region it touches.
    pub rect: CellRect,
    /// Each cell no region covers, and each region, once: the cell that
    /// holds its text and the rectangle it spans.
    pub units: Vec<(TreeID, CellRect)>,
}

impl CellSelection {
    /// The selection between two cells of `table`, or why there is none.
    /// `None` names a table that is not one.
    pub(super) fn read(
        tree: &LoroTree,
        table: &TreeID,
        start: CellPos,
        end: CellPos,
    ) -> Option<Result<Self, ProseRefusal>> {
        let grid = Grid::read(tree, table)?;
        let cols = Len::<Col>::of(document::col_widths(tree, table).len());
        let rect = CellRect::spanning(start, end);
        if rect.bottom_right.row >= grid.row_count().as_end()
            || rect.bottom_right.col >= cols.as_end()
        {
            return Some(Err(ProseRefusal::OutsideTheGrid));
        }
        let (standing, _) = surviving_regions(&grid, &document::regions(tree, table));
        let rect = grown(rect, standing.iter().map(|(_, covered)| *covered));
        let mut units: Vec<(TreeID, CellRect)> = Vec::new();
        for position in rect.cells() {
            let unit = match standing
                .iter()
                .find(|(_, covered)| covered.contains(position))
            {
                Some((region, covered)) => (region.anchor, *covered),
                None => match grid.cell(position) {
                    Some(cell) => (cell, CellRect::cell(position)),
                    None => continue,
                },
            };
            if !units.contains(&unit) {
                units.push(unit);
            }
        }
        Some(Ok(Self { grid, rect, units }))
    }
}

/// `rect` grown until it holds each region it touches (`PROSE-FEAT-434`).
fn grown(rect: CellRect, regions: impl Iterator<Item = CellRect> + Clone) -> CellRect {
    let mut rect = rect;
    loop {
        let next = regions
            .clone()
            .filter(|region| region.overlaps(rect))
            .fold(rect, CellRect::union);
        if next == rect {
            return rect;
        }
        rect = next;
    }
}
