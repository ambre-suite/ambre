//! The seal of the local store's rows, as the Main thread asks for it
//! (`ambre-spec-residency.md` section 3).
//!
//! The Sync worker holds the key and seals each row on request. This thread
//! moves the sealed bytes to the store and back, and never holds the key
//! (`RESID-025`, `RESID-026`). Requests ride the service plane, so Logic
//! relays them verbatim, and their answers are taken off the switchboard
//! before any view sees them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ambre_core::{Payload, SealedRowBytes};

use ambre_bus::{Confidential, Plaintext, Request, RestCommand, RestEvent, RowPlace, SealedRow};
use ambre_core::Seq;
use ambre_logic::app::LogicCommand;

use crate::outbox::ShellOutbox;

/// What rows read back open to, one slot each: `None` when the store is
/// locked.
///
/// Written out at its uses, the type fails `clippy::type_complexity`.
type Opened = Box<dyn FnOnce(Option<Vec<Option<Confidential<Plaintext>>>>)>;

enum Pending {
    /// What one sealed row comes back as: `None` when the store is locked.
    Seal(Box<dyn FnOnce(Option<Payload<SealedRowBytes>>)>),
    Open(Opened),
}

/// The requests to the Sync worker's seal, and what each answer goes to.
#[derive(Clone)]
pub(crate) struct Vault {
    inner: Rc<RefCell<Inner>>,
}

struct Inner {
    /// The launcher's outbox, which holds a request the channel to Logic did
    /// not take, in order with every other launcher command (`BUS-011`).
    to_logic: ShellOutbox,
    waiting: HashMap<Seq<Request>, Pending>,
}

impl Vault {
    pub(crate) fn new(to_logic: ShellOutbox) -> Self {
        Self {
            inner: Rc::new(RefCell::new(Inner {
                to_logic,
                waiting: HashMap::new(),
            })),
        }
    }

    /// Seal `plaintext` for its `place`, and hand `done` the sealed bytes.
    pub(crate) fn seal(
        &self,
        place: RowPlace,
        plaintext: Confidential<Plaintext>,
        done: impl FnOnce(Option<Payload<SealedRowBytes>>) + 'static,
    ) {
        let cmd = RestCommand::SealLocalRow { place, plaintext };
        self.ask(cmd, Pending::Seal(Box::new(done)));
    }

    /// Open `rows` read back from the store, and hand `done` one slot per
    /// row. A row that does not open is `None` in its slot (`RESID-027`).
    pub(crate) fn open(
        &self,
        rows: Vec<SealedRow>,
        done: impl FnOnce(Option<Vec<Option<Confidential<Plaintext>>>>) + 'static,
    ) {
        if rows.is_empty() {
            done(Some(Vec::new()));
            return;
        }
        self.ask(
            RestCommand::OpenLocalRows { rows },
            Pending::Open(Box::new(done)),
        );
    }

    /// Send one request. A request the outbox refuses answers `None` at once,
    /// as a locked store does, and so does one no Logic thread will read. Its
    /// caller then keeps the row for a later turn (`BUS-018`).
    fn ask(&self, cmd: RestCommand, pending: Pending) {
        let id = ambre_bus::next_request();
        let to_logic = self.inner.borrow().to_logic.clone();
        self.inner.borrow_mut().waiting.insert(id, pending);
        // The borrow ends before the send, and before an answer that may ask
        // again.
        if !to_logic.send(LogicCommand::Rest { id, cmd }).accepted() {
            let _ = self.answer(Some(id), RestEvent::LocalStoreLocked);
        }
    }

    /// Take the answer to one of this vault's requests, by value. Each opened
    /// row then reaches `done` with one owner, so it moves out of its wrapper
    /// with no copy. An event that is not the vault's comes back for the rest
    /// of the relay.
    pub(crate) fn answer(&self, id: Option<Seq<Request>>, evt: RestEvent) -> Option<RestEvent> {
        let pending = id.and_then(|id| self.inner.borrow_mut().waiting.remove(&id));
        let Some(pending) = pending else {
            return Some(evt);
        };
        // The borrow ends before the answer runs, which may ask again.
        match (pending, evt) {
            (Pending::Seal(done), RestEvent::LocalRowSealed { sealed }) => done(Some(sealed)),
            (Pending::Open(done), RestEvent::LocalRowsOpened { rows }) => done(Some(rows)),
            (Pending::Seal(done), _) => done(None),
            (Pending::Open(done), _) => done(None),
        }
        None
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "vault_tests.rs"]
mod tests;
