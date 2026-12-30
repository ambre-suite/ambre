//! A chart cut or copied, until a paste brings it back (`TRAME-UI-380`).
//!
//! The Logic thread keeps the chart itself, under the ticket of its copy. The
//! system clipboard takes the cells the chart reads, so a paste elsewhere
//! still lands something.

use ambre_bus::CopyTicket;
use ambre_core::id::{Floating, Id};

use super::record::{Body, FloatingRecord};
use crate::TrameEvent;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{CellPos, ClipboardPayload, FloatingPlace, StackEnd};

/// The last object cut or copied in this document.
pub(super) struct HeldChart {
    ticket: CopyTicket,
    record: FloatingRecord,
}

impl TrameState {
    /// Keep the chart `id` under `ticket`, and answer the cells it reads. A
    /// chart a peer deleted answers no cell, and leaves the last one held.
    pub(in crate::logic) fn copy_chart(
        &mut self,
        ticket: CopyTicket,
        id: &Id<Floating>,
    ) -> TrameOutcome {
        let record = self.record_of(id);
        let held = record.filter(|record| !matches!(record.body, Body::Later));
        let cells = held.as_ref().map(|record| self.cells_of_chart(record));
        if let Some(record) = held {
            self.floating.clip = Some(HeldChart { ticket, record });
        }
        let cells = cells.unwrap_or_default();
        TrameOutcome::display_only(vec![TrameEvent::Clipboard(ticket, cells)])
    }

    /// Whether a chart is held under `ticket`.
    pub(super) fn holds_chart(&self, ticket: CopyTicket) -> bool {
        let held = self.floating.clip.as_ref();
        held.is_some_and(|held| held.ticket == ticket)
    }

    /// The cells the chart of `record` reads. Empty when they stand on another
    /// sheet, which the view does not show.
    fn cells_of_chart(&self, record: &FloatingRecord) -> ClipboardPayload {
        let source = record.body.chart().and_then(|chart| chart.range.as_ref());
        source
            .filter(|range| range.sheet().is_none_or(|sheet| sheet == self.active_sheet))
            .and_then(|range| range.place(&self.index))
            .and_then(|range| crate::logic::cut::used_part(&self.index, range))
            .map(|range| self.payload_of(range, range.cells()))
            .unwrap_or_default()
    }

    /// The chart held under `ticket`, in front of the others. It stands beside
    /// `near`, or with its corner on the cell `at`. `None` once another
    /// document or another copy took the clipboard.
    pub(super) fn pasted(
        &self,
        ticket: CopyTicket,
        near: Option<&Id<Floating>>,
        at: CellPos,
    ) -> Option<FloatingRecord> {
        let held = self.floating.clip.as_ref()?;
        if held.ticket != ticket {
            return None;
        }
        let mut record = held.record.clone();
        let place = match near.and_then(|id| self.record_of(id)) {
            Some(near) => self.beside(&self.floating_place(&near)),
            None => FloatingPlace {
                cell: at,
                inset: ambre_core::Point::default(),
                ..self.floating_place(&record)
            },
        };
        record.corner = Some(self.corner_of(&place));
        record.stack = self.stack_end(StackEnd::Front);
        Some(record)
    }
}
