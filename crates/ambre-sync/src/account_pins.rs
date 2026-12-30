//! The opens that wait for the inviter pins of the account
//! (`ambre-spec-membership.md` section 3, `SYNC-427`).
//!
//! A device the user just signed in on kept no pin. The settings document
//! holds the pins the other devices proved, and it opens beside the first
//! documents. An open refused for want of a pin thus waits for them, and
//! goes again with the pin of its document. With none, it fails as before.

use super::*;
use ambre_bus::OpenFailure;
use ambre_core::InviterPin;

/// Whether the pins of the account are in.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Pins {
    /// The settings document is on its way: a refused open waits.
    #[default]
    Awaited,
    /// They came, or none will in this session.
    Settled,
}

/// Whether the Logic thread heard that an open failed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Heard {
    /// The open waits, and nobody heard of it.
    No,
    /// The open failed. A pin that comes later opens the document anew.
    Yes,
}

/// The opens refused for want of a pin, for the session.
#[derive(Default)]
pub(crate) struct AccountPins {
    pins: Pins,
    /// The settings document, once the Logic thread opens it.
    settings: Option<Id<Document>>,
    refused: HashMap<Id<Document>, (DocType, Heard)>,
}

impl SyncState {
    /// The open of `document_id` found no pin to check its log against.
    /// A pin that came while the open ran is one the open never saw, so the
    /// open goes again under it. An open with a pin is never refused so.
    pub(crate) fn open_unpinned(&mut self, document_id: Id<Document>, doc_type: DocType) {
        if self.pinned_inviters.contains_key(&document_id) {
            self.opening.remove(&document_id);
            self.open_session(document_id, doc_type);
            return;
        }
        let heard = match self.account_pins.pins {
            Pins::Awaited if doc_type != DocType::Settings => Heard::No,
            Pins::Awaited | Pins::Settled => Heard::Yes,
        };
        self.account_pins
            .refused
            .insert(document_id, (doc_type, heard));
        if heard == Heard::Yes {
            self.open_failed(document_id, OpenFailure::NeedsLink);
        }
    }

    /// The Logic thread opens `document_id` as `doc_type`.
    pub(crate) fn pins_opening(&mut self, document_id: Id<Document>, doc_type: DocType) {
        self.account_pins.refused.remove(&document_id);
        if doc_type == DocType::Settings {
            self.account_pins.settings = Some(document_id);
        }
    }

    /// The Logic thread closed `document_id`: its open waits no more.
    pub(crate) fn pins_closed(&mut self, document_id: Id<Document>) {
        if let Some((_, Heard::No)) = self.account_pins.refused.remove(&document_id) {
            self.opening.remove(&document_id);
        }
    }

    /// The settings document of this session cannot open, so no pin comes.
    pub(crate) fn pins_lost(&mut self) {
        self.take_account_pins(Vec::new());
    }

    /// The open of `document_id` failed. That of the settings brings no pin.
    pub(crate) fn pins_open_failed(&mut self, document_id: Id<Document>) {
        if self.account_pins.settings == Some(document_id) {
            self.pins_lost();
        }
    }

    /// The pins the account holds and this device kept none of. Each open
    /// that waited goes again with its pin, or fails with none. A space whose
    /// open failed before opens with the next listing.
    pub(crate) fn take_account_pins(&mut self, pins: Vec<(Id<Document>, FixedBytes<InviterPin>)>) {
        self.account_pins.pins = Pins::Settled;
        let mut listing = Listing::Fresh;
        for (document_id, inviter) in pins {
            self.pinned_inviters.insert(document_id, inviter);
            match self.account_pins.refused.remove(&document_id) {
                Some((DocType::Murmure, Heard::Yes)) => listing = Listing::Stale,
                Some((doc_type, _)) => {
                    self.opening.remove(&document_id);
                    self.open_session(document_id, doc_type);
                }
                None => {}
            }
        }
        let waited: Vec<Id<Document>> = self
            .account_pins
            .refused
            .iter_mut()
            .filter(|(_, (_, heard))| *heard == Heard::No)
            .map(|(document_id, (_, heard))| {
                *heard = Heard::Yes;
                *document_id
            })
            .collect();
        for document_id in waited {
            self.open_failed(document_id, OpenFailure::NeedsLink);
        }
        if listing == Listing::Stale {
            self.handle_list_member_channels();
        }
    }
}

/// Whether the listing of the channels shows what the pins now admit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Listing {
    Fresh,
    Stale,
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "account_pins_tests.rs"]
mod tests;
