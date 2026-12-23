//! The link a cell stores (`trame-cell-links`).
//!
//! `links_{sheet}` maps a cell key to the address of the cell's link, a
//! String. The cell map keeps the text, so the two change apart. An edit of
//! the text keeps the link, and taking the link off keeps the text
//! (`TRAME-FEAT-070`, `TRAME-FEAT-079`). The key is the cell key. A link
//! follows its cell through a sort and a move, and a delete of its line
//! purges it (`TRAME-FEAT-071`, `TRAME-FEAT-072`).
//!
//! Nothing checks an address when a peer writes it. An address that is no
//! web address stays in the document, for an export to carry. The view
//! neither draws nor follows it (`TRAME-UI-216`).

use ambre_core::LinkUrl;
use loro::LoroValue;

use super::cells::cell_value;
use super::document::schema::{SheetContainer, SheetRoot};
use super::formula::text::{CellText, SourceForm};
use super::outcome::TrameOutcome;
use super::*;
use crate::message::{TrameConstruct, TrameReport};
use ambre_bus::interop::{Occurrences, Outcome};
use ambre_core::Count;
use ambre_xlsx::report::XlsxConstruct;

impl TrameState {
    /// The map that holds the links of `sheet`.
    pub(super) fn links_map(&self, sheet: &Id<Sheet>) -> loro::LoroMap {
        self.doc
            .get_map(SheetContainer::of(SheetRoot::Links, sheet).as_str())
    }

    /// The link the cell at `at` of the active sheet stores, read from
    /// `links`, the active sheet's map. A value no build writes reads as no
    /// link.
    pub(super) fn link_in(
        links: &loro::LoroMap,
        index: &SheetIndex,
        at: CellPos,
    ) -> Option<LinkUrl> {
        match cell_value(links, index, at)? {
            LoroValue::String(address) => Some(LinkUrl::new(address.to_string())),
            _ => None,
        }
    }

    /// The link the cell at `at` of the active sheet stores.
    pub(crate) fn cell_link(&self, at: CellPos) -> Option<LinkUrl> {
        Self::link_in(&self.links_map(&self.active_sheet), &self.index, at)
    }

    /// Set the link of the active cell, or take it off (`TRAME-FEAT-076`,
    /// `TRAME-FEAT-078`).
    /// A merged block's master carries it. A blank address takes the link
    /// off. A cell with no text takes the address as its text too, so the
    /// link shows. The writes commit once: one undo item, one delta.
    pub(super) fn set_cell_link(&mut self, link: Option<LinkUrl>) -> TrameOutcome {
        let at = self.merge_master(self.active);
        let link = link.filter(|link| !link.as_str().trim().is_empty());
        // A gesture that changes nothing writes nothing (`TRAME-FEAT-080`).
        if self.cell_link(at) == link {
            return TrameOutcome::display_only(vec![self.style_state_event()]);
        }
        let map = self.links_map(&self.active_sheet);
        match &link {
            Some(address) => {
                if let Err(refused) = self.materialize(at) {
                    return TrameOutcome::display_only(vec![refused.notice()]);
                }
                let Some(key) = self.index.key_at(at) else {
                    return TrameOutcome::display_only(Vec::new());
                };
                let _ = map.insert(key.as_str(), address.as_str());
                if self.cell_raw(at).as_str().is_empty() {
                    self.write_cell(
                        at,
                        &CellText::<SourceForm>::new(address.as_str().to_owned()),
                    );
                }
            }
            // Off under every live element of the cell's lines, so no link a
            // hidden element holds shows through (`TRAME-279`).
            None => {
                for key in self.index.keys_at(at) {
                    if map.get(key.as_str()).is_some() {
                        let _ = map.delete(key.as_str());
                    }
                }
            }
        }
        // The cell draws its link: it repaints with the cells the engine
        // changed, though the engine reads no link.
        self.engine.changed.insert(self.active_cell_id(at));
        let mut outcome = self.finish_cell_writes();
        outcome.display.push(self.style_state_event());
        outcome
    }
}

impl TrameState {
    /// Write the link an import read onto the cell `at` of the active sheet
    /// (`TRAME-IO-114`). The text of the cell is the import's own. `false`
    /// when the grid refused the cell. The caller commits.
    pub(super) fn import_link(&mut self, at: CellPos, address: &str) -> bool {
        if self.materialize(at).is_err() {
            return false;
        }
        let Some(key) = self.index.key_at(at) else {
            return false;
        };
        self.links_map(&self.active_sheet.clone())
            .insert(key.as_str(), address)
            .is_ok()
    }

    /// Write up to `room` of `links` onto their cells, and count each one
    /// the grid refused (`TRAME-IO-114`). Answers how many it took. The
    /// caller commits.
    pub(super) fn import_links(&mut self, links: &mut Vec<ImportedLink>, room: usize) -> usize {
        let taken: Vec<_> = links.drain(..links.len().min(room)).collect();
        for (at, address) in &taken {
            if !self.import_link(*at, address) {
                self.links_dropped = self.links_dropped.saturating_add(1);
            }
        }
        taken.len()
    }

    /// Name in `report` the notes and the links of the running import that
    /// no write took, and start both counts again (`TRAME-IO-111`,
    /// `TRAME-IO-114`).
    pub(super) fn report_unwritten_marks(&mut self, report: &mut TrameReport) {
        report.record_count(
            TrameConstruct::Excel(XlsxConstruct::Comment),
            Outcome::Dropped,
            Count::<Occurrences>::of(std::mem::take(&mut self.notes_dropped)),
        );
        report.record_count(
            TrameConstruct::Excel(XlsxConstruct::Hyperlink),
            Outcome::Dropped,
            Count::<Occurrences>::of(std::mem::take(&mut self.links_dropped)),
        );
    }

    /// The links of sheet `id`, one per cell, in row-major order
    /// (`TRAME-IO-115`). A key whose cell no longer resolves leaves none.
    pub(super) fn excel_links(
        &self,
        id: &Id<Sheet>,
        index: &SheetIndex,
    ) -> Vec<ambre_xlsx::model::Link> {
        let LoroValue::Map(stored) = self.links_map(id).get_value() else {
            return Vec::new();
        };
        let mut links: Vec<_> = stored
            .iter()
            .filter_map(|(key, value)| {
                let LoroValue::String(address) = value else {
                    return None;
                };
                let (at, _) = index.place(key)?;
                let at = ambre_xlsx::cellref::CellRef::new(
                    ambre_core::index::Pos::new(at.row.get()),
                    ambre_core::index::Pos::new(at.col.get()),
                )?;
                Some(ambre_xlsx::model::Link {
                    at,
                    address: address.to_string(),
                })
            })
            .collect();
        links.sort_by_key(|link| (link.at.row, link.at.col));
        links.dedup_by_key(|link| link.at);
        links
    }
}

/// One link of a running import: its cell and the address the file names.
pub(super) type ImportedLink = (CellPos, String);

/// The links of one sheet of an Excel import whose cell lies in the grid,
/// each an address to store (`TRAME-IO-114`). `report` counts each link past
/// the grid as dropped, as the import drops its cell.
pub(super) fn sheet_links(
    links: &[ambre_xlsx::model::Link],
    report: &mut TrameReport,
) -> Vec<ImportedLink> {
    let kept: Vec<ImportedLink> = links
        .iter()
        .filter_map(|link| {
            let (row, col) = (link.at.row.get(), link.at.col.get());
            (row < crate::TOTAL_ROWS.get() && col < crate::TOTAL_COLS.get()).then(|| {
                let at = CellPos::new(Pos::new(row), Pos::new(col));
                (at, link.address.clone())
            })
        })
        .collect();
    report.record_count(
        TrameConstruct::Excel(XlsxConstruct::Hyperlink),
        Outcome::Dropped,
        Count::<Occurrences>::of(links.len() - kept.len()),
    );
    kept
}

/// The unit tests of the links of a sheet.
#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
