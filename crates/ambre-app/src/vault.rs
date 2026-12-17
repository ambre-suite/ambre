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

use ambre_core::{FixedBytes, Payload, RowTag, SealedRowBytes};

use ambre_bus::{
    Confidential, Plaintext, Request, RestCommand, RestEvent, RowLabel, RowPlace, SealedRow,
};
use ambre_core::Seq;
use ambre_logic::app::LogicCommand;
use ambre_logic::store_rows::TagBook;
use wasm_bindgen::JsValue;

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
    /// The tag of each label, in order: `None` when the store is locked.
    Tag(Tagged),
}

/// What the tags of a request come back as.
type Tagged = Box<dyn FnOnce(Option<Vec<FixedBytes<RowTag>>>)>;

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
    /// The tags the worker answered on this page. A label tags alike for
    /// the whole session, so each is asked once (`RESID-035`).
    book: Rc<RefCell<TagBook>>,
}

impl Vault {
    pub(crate) fn new(to_logic: ShellOutbox) -> Self {
        Self {
            inner: Rc::new(RefCell::new(Inner {
                to_logic,
                waiting: HashMap::new(),
                book: Rc::new(RefCell::new(TagBook::default())),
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

    /// Tag each of `labels`, for the row keys of the store, and hand `done`
    /// one tag per label in their order (`RESID-035`).
    pub(crate) fn tag(
        &self,
        labels: Vec<RowLabel>,
        done: impl FnOnce(Option<Vec<FixedBytes<RowTag>>>) + 'static,
    ) {
        if labels.is_empty() {
            done(Some(Vec::new()));
            return;
        }
        self.ask(
            RestCommand::TagLocalRows { labels },
            Pending::Tag(Box::new(done)),
        );
    }

    /// The tag of each of `labels`, in order, through `done`. The tags this
    /// page holds answer at once, and the others are asked in one request.
    /// `None` when the store is locked.
    pub(crate) fn tags_of(
        &self,
        labels: Vec<RowLabel>,
        done: impl FnOnce(Option<Vec<FixedBytes<RowTag>>>) + 'static,
    ) {
        let missing = self.with_book(|book| book.missing(&labels));
        if missing.is_empty() {
            done(self.with_book(|book| book.tags(&labels)));
            return;
        }
        let book = Rc::clone(&self.inner.borrow().book);
        self.tag(missing.clone(), move |tags| {
            let Some(tags) = tags else {
                done(None);
                return;
            };
            let mut held = book.borrow_mut();
            for (label, tag) in missing.into_iter().zip(tags) {
                held.learn(label, tag);
            }
            let tags = held.tags(&labels);
            drop(held);
            done(tags);
        });
    }

    /// The tag this page holds for `label`, if the worker answered it.
    pub(crate) fn known_tag(&self, label: &RowLabel) -> Option<FixedBytes<RowTag>> {
        self.with_book(|book| book.tag(label))
    }

    /// Run `read` on the tags this page holds. The borrow ends with it.
    pub(crate) fn with_book<R>(&self, read: impl FnOnce(&mut TagBook) -> R) -> R {
        let book = Rc::clone(&self.inner.borrow().book);
        read(&mut book.borrow_mut())
    }

    /// [`Vault::open`], as a future the Main thread awaits.
    pub(crate) async fn opened(
        &self,
        rows: Vec<SealedRow>,
    ) -> Option<Vec<Option<Confidential<Plaintext>>>> {
        let vault = self.clone();
        settle(move |done| vault.open(rows, done)).await.flatten()
    }

    /// [`Vault::seal`], as a future the Main thread awaits: `None` when the
    /// store is locked.
    pub(crate) async fn sealed(
        &self,
        place: RowPlace,
        plaintext: Confidential<Plaintext>,
    ) -> Option<Payload<SealedRowBytes>> {
        let vault = self.clone();
        settle(move |done| vault.seal(place, plaintext, done))
            .await
            .flatten()
    }

    /// [`Vault::tags_of`], as a future the Main thread awaits.
    pub(crate) async fn tagged(&self, labels: Vec<RowLabel>) -> Option<Vec<FixedBytes<RowTag>>> {
        let vault = self.clone();
        settle(move |done| vault.tags_of(labels, done))
            .await
            .flatten()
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
            (Pending::Tag(done), RestEvent::LocalRowsTagged { tags }) => done(Some(tags)),
            (Pending::Seal(done), _) => done(None),
            (Pending::Open(done), _) => done(None),
            (Pending::Tag(done), _) => done(None),
        }
        None
    }
}

/// The answer `start` hands its callback, awaited. The callback resolves a
/// promise, so the answer may come at once or on a later turn. `None` when
/// the callback was dropped unanswered.
async fn settle<T: 'static>(start: impl FnOnce(Box<dyn FnOnce(T)>)) -> Option<T> {
    let slot: Rc<RefCell<Option<T>>> = Rc::new(RefCell::new(None));
    let mut start = Some(start);
    let filled = Rc::clone(&slot);
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        let filled = Rc::clone(&filled);
        if let Some(start) = start.take() {
            start(Box::new(move |value| {
                *filled.borrow_mut() = Some(value);
                let _ = resolve.call0(&JsValue::NULL);
            }));
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
    slot.borrow_mut().take()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "vault_tests.rs"]
mod tests;
