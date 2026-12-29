//! The inviters earlier opens proved, as the Main thread holds them
//! (`ambre-spec-membership.md` section 3).
//!
//! The database of each user keeps one pin per document (`SYNC-238`,
//! `SYNC-244`, `RESID-037`). The Main thread reads the signed-in user's pins once per
//! page, and routes no open before they arrive (`SYNC-240`). It reads no
//! pin before a session names the user, so one account's pins never reach
//! another account's opens. The open of a kept document then checks its log against
//! the kept pin. A kept pin wins over the pin of a link, and is never
//! replaced (`SYNC-239`).
//!
//! A Murmure page names no document, so the Main thread cannot tell which
//! opens its session asks for. Its boot waits for the store too, and every
//! kept pin goes ahead of it (`SYNC-243`).
//!
//! The store of each user keeps, per log, where the log stood when the Sync
//! worker last accepted a key of it (`SYNC-290`). The Main thread reads them
//! with the pins and sends each one ahead of every open of the session. A
//! sign-in of the same user on the page sends them again from memory.

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::rc::Rc;

use ambre_core::id::{Document, Id, User};
use ambre_core::{FixedBytes, InviterPin};

/// The kept pins, shared by the store's link and the route binding.
#[derive(Clone, Default)]
pub(crate) struct KeptInviters(Rc<RefCell<Held>>);

/// The signed-in user, and the pins the store answered for that user.
#[derive(Default)]
struct Held {
    /// The user the session names, `None` before a session.
    user: Option<Id<User>>,
    kept: Kept,
    /// The logs the store answered for that user, and each one the Sync
    /// worker moved since, by the log's document (`SYNC-290`).
    logs: HashMap<Id<Document>, ambre_bus::KeptLog>,
}

/// Whether the store answered yet, for the signed-in user.
#[derive(Default)]
enum Kept {
    /// No session names a user, or the store has not answered for that
    /// user: no open may go.
    #[default]
    Reading,
    /// The store answered, with no pin at all included.
    Read(HashMap<Id<Document>, FixedBytes<InviterPin>>),
}

/// What a session's user asks of the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Load {
    /// The user is new to this page: the store reads that user's pins.
    Needed,
    /// The page names that user already: its pins are read or on the way.
    Asked,
}

/// The pin an open sends ahead of it, once the store answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenPin {
    /// The store has not answered: the open waits.
    Waiting,
    /// The pin to send, or none.
    Ready(Option<FixedBytes<InviterPin>>),
}

/// What an open's proof adds to the kept pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Proof {
    /// The pin may be new to the store, which takes the write.
    Fresh,
    /// The document keeps a pin already: the store has its row.
    Held,
}

/// Every kept pin, once the store answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum KeptPins {
    /// The store has not answered: the Murmure boot waits.
    Waiting,
    /// Each kept pin, with its document.
    Ready(Vec<(Id<Document>, FixedBytes<InviterPin>)>),
}

impl KeptInviters {
    /// A session names `user`. A new user drops every pin held so far, so
    /// no pin of another account reaches its opens (`SYNC-244`).
    pub(crate) fn signed_in(&self, user: Id<User>) -> Load {
        let mut held = self.0.borrow_mut();
        if held.user == Some(user) {
            return Load::Asked;
        }
        *held = Held {
            user: Some(user),
            kept: Kept::Reading,
            logs: HashMap::new(),
        };
        Load::Needed
    }

    /// The store answered with `logs` for `user`. A log the worker moved on
    /// this page already stays. An answer for another user is dropped.
    pub(crate) fn read_logs(&self, user: Id<User>, logs: Vec<(Id<Document>, ambre_bus::KeptLog)>) {
        let mut held = self.0.borrow_mut();
        if held.user != Some(user) {
            return;
        }
        for (document_id, kept) in logs {
            held.logs.entry(document_id).or_insert(kept);
        }
    }

    /// The Sync worker moved the log of `document_id` to `kept`, which the
    /// store writes too (`SYNC-290`).
    pub(crate) fn keep_log(&self, document_id: Id<Document>, kept: ambre_bus::KeptLog) {
        self.0.borrow_mut().logs.insert(document_id, kept);
    }

    /// Every kept log of the session's user, each sent to the Sync worker
    /// ahead of the opens of a session (`SYNC-290`).
    pub(crate) fn logs(&self) -> Vec<(Id<Document>, ambre_bus::KeptLog)> {
        self.0
            .borrow()
            .logs
            .iter()
            .map(|(document_id, kept)| (*document_id, kept.clone()))
            .collect()
    }

    /// Every kept log of the session's user, each as a command for the Sync
    /// worker, then a read of the document list. The listing of the session
    /// left before the logs, so it showed no name. The read after them shows
    /// each name the kept writers admit (`SYNC-336`). With no kept log, no
    /// command goes.
    pub(crate) fn log_commands(&self) -> Vec<ambre_logic::app::LogicCommand> {
        let mut commands: Vec<_> = self
            .logs()
            .into_iter()
            .map(
                |(document_id, kept)| ambre_logic::app::LogicCommand::KeepLog { document_id, kept },
            )
            .collect();
        if !commands.is_empty() {
            commands.push(ambre_logic::app::LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: ambre_bus::RestCommand::ListDocuments,
            });
        }
        commands
    }

    /// The user the session names, `None` before a session.
    #[cfg(test)]
    pub(crate) fn user(&self) -> Option<Id<User>> {
        self.0.borrow().user
    }

    /// The store answered with `pins` for `user`, empty when it never
    /// opened. An answer for another user than the session's is dropped.
    pub(crate) fn read(&self, user: Id<User>, pins: Vec<(Id<Document>, FixedBytes<InviterPin>)>) {
        let mut held = self.0.borrow_mut();
        if held.user != Some(user) {
            return;
        }
        let kept = &mut held.kept;
        match kept {
            Kept::Reading => *kept = Kept::Read(pins.into_iter().collect()),
            Kept::Read(held) => {
                for (document_id, pin) in pins {
                    held.entry(document_id).or_insert(pin);
                }
            }
        }
    }

    /// An open proved `pin` for `document_id`. It becomes the kept pin,
    /// unless the document keeps one already (`SYNC-239`). Each Murmure open
    /// proves its pin again, so a held one asks no write of the store.
    pub(crate) fn keep(&self, document_id: Id<Document>, pin: FixedBytes<InviterPin>) -> Proof {
        match &mut self.0.borrow_mut().kept {
            Kept::Reading => Proof::Fresh,
            Kept::Read(held) => match held.entry(document_id) {
                Entry::Occupied(_) => Proof::Held,
                Entry::Vacant(slot) => {
                    slot.insert(pin);
                    Proof::Fresh
                }
            },
        }
    }

    /// Keeps the pins another device of the account proved, and answers the
    /// ones this device kept none of (`SYNC-425`). A pin it kept stays
    /// (`SYNC-239`), and the log says that the two differ. Both signed the log
    /// their own device read, so neither is wrong.
    pub(crate) fn keep_account(
        &self,
        mut pins: Vec<(Id<Document>, FixedBytes<InviterPin>)>,
    ) -> Vec<(Id<Document>, FixedBytes<InviterPin>)> {
        let differ = pins
            .iter()
            .filter(|(document_id, pin)| {
                matches!(self.pin(*document_id, None), OpenPin::Ready(Some(own)) if own != *pin)
            })
            .count();
        if differ > 0 {
            tracing::warn!("Persistence: {differ} kept inviters differ from the account's");
        }
        pins.retain(|(document_id, pin)| self.keep(*document_id, *pin) == Proof::Fresh);
        pins
    }

    /// Every kept pin, which the Murmure boot sends ahead of it
    /// (`SYNC-243`).
    pub(crate) fn every(&self) -> KeptPins {
        match &self.0.borrow().kept {
            Kept::Reading => KeptPins::Waiting,
            Kept::Read(held) => KeptPins::Ready(held.iter().map(|(d, p)| (*d, *p)).collect()),
        }
    }

    /// The pin the open of `document_id` sends: the kept one, else the pin
    /// `linked` of its link.
    pub(crate) fn pin(
        &self,
        document_id: Id<Document>,
        linked: Option<FixedBytes<InviterPin>>,
    ) -> OpenPin {
        match &self.0.borrow().kept {
            Kept::Reading => OpenPin::Waiting,
            Kept::Read(held) => OpenPin::Ready(held.get(&document_id).copied().or(linked)),
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;
