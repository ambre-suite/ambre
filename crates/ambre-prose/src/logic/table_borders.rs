//! The borders of a selection of cells: a preset drawn with one pen, on each
//! edge the shared resolver names (`features/ambre-spec-prose-table-configuration.md`).

use ambre_bus::app::grid::{CellPos, preset_edges};
use ambre_core::{BorderPen, BorderPreset, CellEdges as Edges};
use loro::{LoroValue, TreeID};

use super::ProseState;
use super::table_selection::CellSelection;
use crate::logic::document::{self, AttrKey, RefusalCause, Side, WriteError};
use crate::logic::outcome::ProseOutcome;
use crate::message::CellEdge;

impl ProseState {
    /// Draw `preset` with `pen` over the rectangle between two cells, grown
    /// to hold each region it touches (`PROSE-FEAT-381`). Each edge the
    /// resolver names takes the whole pen (`PROSE-FEAT-399`), an inner edge
    /// on both of its cells (`PROSE-FEAT-400`). Clear removes the four edges
    /// (`PROSE-FEAT-401`). The older keys stay written for an older peer
    /// (`PROSE-FEAT-383`).
    pub(super) fn draw_table_borders(
        &mut self,
        table: &TreeID,
        start: CellPos,
        end: CellPos,
        preset: BorderPreset,
        pen: BorderPen,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let selection = match CellSelection::read(&tree, table, start, end) {
            None => return Self::err_no_block(table),
            Some(Err(refusal)) => return ProseOutcome::refused(refusal),
            Some(Ok(selection)) => selection,
        };
        let edge = (preset != BorderPreset::None).then(|| CellEdge::of_pen(pen.line, pen.colour));
        let mut wrote = false;
        for (cell, span) in selection.units {
            let reached = preset_edges(preset, selection.rect, span);
            let sides: Vec<Side> = Side::ALL
                .into_iter()
                .filter(|side| reached.contains(side_edge(*side)))
                .collect();
            if sides.is_empty() {
                continue;
            }
            if let Err(e) = self.write_edges(&cell, &sides, edge) {
                return Self::err_write(e);
            }
            wrote = true;
        }
        if !wrote {
            return ProseOutcome::nothing();
        }
        self.commit_with(Vec::new())
    }

    /// Write `edge` on each of `sides` of `cell`: the whole edge, then the
    /// width and the colour an older peer reads. The caller commits.
    pub(crate) fn write_edges(
        &self,
        cell: &TreeID,
        sides: &[Side],
        edge: Option<CellEdge>,
    ) -> Result<(), WriteError> {
        let tree = document::blocks(&self.doc);
        let Some(attrs) = document::node_of(&tree, cell).and_then(|n| document::attrs_at(&n))
        else {
            return Err(WriteError::Refused(RefusalCause::AttrMapRefused));
        };
        let width = edge.map_or(0.0, |edge| f64::from(edge.width.get()));
        for side in sides {
            attrs.insert(side.pen_key(), LoroValue::from(document::encode_edge(edge)))?;
            attrs.insert(side.width_key(), LoroValue::from(width))?;
        }
        if let Some(edge) = edge {
            attrs.insert(AttrKey::EdgeColor, LoroValue::from(edge.colour.to_string()))?;
        }
        Ok(())
    }
}

/// The shared edge of one side of a cell.
fn side_edge(side: Side) -> ambre_core::Flags<Edges> {
    match side {
        Side::Top => Edges::TOP,
        Side::Bottom => Edges::BOTTOM,
        Side::Left => Edges::LEFT,
        Side::Right => Edges::RIGHT,
    }
}

#[cfg(test)]
#[path = "table_borders_tests.rs"]
mod tests;
