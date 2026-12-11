//! The watch of the sender one receive transform carries (`CALL-047`, `CALL-084`).

use ambre_core::{MediaSlot, SenderIndex, Seq, SlotSender};

/// The sender one receive transform carried last. The SFU moves a slot to another sender at
/// the next packet (`CALL-047`), so the page learns of each move from here (`CALL-084`).
#[derive(Debug)]
pub struct SlotWatch {
    slot: MediaSlot,
    last: Option<Seq<SenderIndex>>,
}

impl SlotWatch {
    /// The watch of the slot `slot`, which has opened no chunk yet.
    #[must_use]
    pub const fn new(slot: MediaSlot) -> Self {
        Self { slot, last: None }
    }

    /// Reads the sender of a chunk the slot opened. Answers the note for the page at the first
    /// chunk of a new sender, and `None` at every other chunk.
    pub fn opened(&mut self, sender: Seq<SenderIndex>) -> Option<SlotSender> {
        if self.last == Some(sender) {
            return None;
        }
        self.last = Some(sender);
        Some(SlotSender {
            slot: self.slot,
            sender,
        })
    }
}
