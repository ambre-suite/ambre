//! The row a list rests on for a link the page followed, until the next press
//! (`features/ambre-spec-murmure-message-links.md section 3`).
use super::state::AT_FRACTION;
use super::{MurmureView, Repaint, Rest, RestRow};
use crate::ui::list::{ListRow, RowKey, row_of};
use crate::ui::message_link::Marking;
use ambre_core::index::{IdxVec, Pos};

impl MurmureView {
    /// Read the link the page followed. A new one brings the list to its
    /// message, a quarter down (`MURMURE-351`).
    pub(super) fn follow_linked(&mut self) {
        let linked = (self.reads.linked)(self.region);
        if linked == self.linked {
            return;
        }
        self.linked = linked;
        self.dirty = Repaint::Due;
        if let Some(row) = linked {
            self.rest = Rest::Row {
                key: RowKey::Message(row.message),
                anchor_y: self.list_height() * AT_FRACTION,
            };
            self.asked_older = None;
            self.kinetic.stop();
        }
    }

    /// The user pressed the region. The mark goes, and what the list shows is
    /// read again (`MURMURE-985`). A message that never came is waited for no
    /// more.
    pub(super) fn leave_linked(&mut self) {
        if self.linked.take().is_none() {
            return;
        }
        (self.reads.leave_link)();
        if self.pending == RestRow::Awaited {
            self.rest = Rest::Latest;
        }
        self.dirty = Repaint::Due;
    }

    /// The row to mark among `keys`.
    pub(super) fn marked_row(&self, keys: &IdxVec<ListRow, RowKey>) -> Option<Pos<ListRow>> {
        self.linked
            .filter(|row| row.marking == Marking::Marked)
            .and_then(|row| row_of(keys, RowKey::Message(row.message)))
    }
}
