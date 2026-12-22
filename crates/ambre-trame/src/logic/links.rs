//! The link a cell stores (`trame-cell-links`).
//!
//! `links_{sheet}` maps a cell key to the address of the cell's link, a
//! String. The cell map keeps the text, so the two change apart. An edit of
//! the text keeps the link, and taking the link off keeps the text
//! (`TRAME-FEAT-094`, `TRAME-FEAT-103`). The key is the cell key. A link
//! follows its cell through a sort and a move, and a delete of its line
//! purges it (`TRAME-FEAT-095`, `TRAME-FEAT-096`).
//!
//! Nothing checks an address when a peer writes it. An address that is no
//! web address stays in the document, for an export to carry. The view
//! neither draws nor follows it (`TRAME-UI-238`).

use ambre_core::LinkUrl;
use loro::LoroValue;

use super::cells::cell_value;
use super::document::schema::{SheetContainer, SheetRoot};
use super::formula::text::{CellText, SourceForm};
use super::outcome::TrameOutcome;
use super::*;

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

    /// Set the link of the active cell, or take it off (`TRAME-FEAT-100`,
    /// `TRAME-FEAT-102`).
    /// A merged block's master carries it. A blank address takes the link
    /// off. A cell with no text takes the address as its text too, so the
    /// link shows. The writes commit once: one undo item, one delta.
    pub(super) fn set_cell_link(&mut self, link: Option<LinkUrl>) -> TrameOutcome {
        let at = self.merge_master(self.active);
        let link = link.filter(|link| !link.as_str().trim().is_empty());
        // A gesture that changes nothing writes nothing (`TRAME-FEAT-104`).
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

/// The unit tests of the links of a sheet.
#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
