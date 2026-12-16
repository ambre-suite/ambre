//! The local store as the Main thread drives it (`ambre-spec-residency.md`
//! section 3).
//!
//! It performs the writes Logic sends, and runs the ledger that keeps the
//! store within its budget. It meets a write the browser refuses for its
//! quota: it frees what the relay holds and retries once. A change the relay
//! has not acknowledged that still does not fit pauses editing, and is
//! retried until it lands or the relay acknowledges it.
//!
//! Each snapshot and each delta reaches the store sealed by the Sync worker,
//! and opens through it on the way back (`RESID-025`). The writes keep the
//! order Logic made them in while their seals are on the way.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use ambre_bus::{DocType, DocumentRow, RowPlace, SealedRow};
use ambre_core::id::{Document, Id, User};
use ambre_core::{Count, NarrowCount};
use ambre_logic::app::LogicCommand;
use ambre_logic::persistence::{PersistenceStore, Stored};
use ambre_logic::seal_queue::SealQueue;
use ambre_logic::store_ledger::{QuotaAttempt, Refusal, RowChange, StoreLedger};
use ambre_logic::{PersistWrite, SealedWrite};
use leptos::prelude::{RwSignal, Update as _};

use crate::vault::Vault;

/// How many frames a write held for the quota waits before it is tried
/// again: about two seconds at 60 Hz.
const RETRY_FRAMES: Count<HeldFrames> = Count::new(120);

/// The frames drawn since the held writes were last tried.
enum HeldFrames {}

impl NarrowCount for HeldFrames {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("HeldFrames");
}

/// Which try of one write this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Attempt {
    /// The write as Logic sent it.
    First,
    /// The one retry after the store freed what the relay holds
    /// (`RESID-017`).
    Retry,
    /// A write held while editing is paused (`RESID-018`).
    Held,
}

/// When the store reads a document's copy back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadBack {
    /// At boot: a store with no copy hands nothing.
    Boot,
    /// Logic asked for the copy, after the writes queued before it.
    Requested,
}

/// Whether Logic adopted the session identity of the page's document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Identity {
    /// No identity yet: the copy would be shown, then rebuilt.
    Pending,
    /// Logic wrote the identity: the copy lands under it.
    Adopted,
}

/// The store, its ledger and the writes the quota holds back.
#[derive(Clone)]
pub(crate) struct LocalStore {
    inner: Rc<Inner>,
}

struct Inner {
    store: PersistenceStore,
    ledger: RefCell<StoreLedger>,
    /// Writes of a change the relay has not acknowledged, which the browser
    /// still refuses. Each is retried until it lands.
    held: RefCell<Vec<(Id<Document>, SealedWrite)>>,
    /// Frames since the held writes were last tried.
    frames: Cell<Count<HeldFrames>>,
    /// The launcher's outbox, which holds what a full queue refuses
    /// (`BUS-011`).
    to_logic: crate::outbox::ShellOutbox,
    vault: Vault,
    /// The writes on their way to the store, behind their seals.
    queue: RefCell<SealQueue>,
    /// The document the page opened on, restored once a session holds the
    /// key and Logic adopted the document's session identity.
    boot: Cell<Option<(DocType, Id<Document>)>>,
    /// Whether Logic adopted the session identity of the page's document.
    boot_identity: Cell<Identity>,
    /// The user the session names, whose row a kept pin takes
    /// (`SYNC-244`). `None` before a session.
    user: Cell<Option<Id<User>>>,
    /// The snapshot and delta writes the browser has not finished.
    in_flight: Cell<Count<InFlightWrites>>,
    /// Whether the page reloads once no write is in flight (`SETTINGS-048`).
    reload: Cell<ReloadOnIdle>,
    /// What reloads the page. A test takes the reload without leaving the
    /// page.
    reloads: Cell<fn()>,
    /// The documents whose answer waits for the writes in flight
    /// (`BUS-048`).
    acks: RefCell<Vec<Id<Document>>>,
    /// The documents a write of which did not land since their last answer:
    /// its seal failed, or the browser refused it (`BUS-048`).
    lost: RefCell<std::collections::HashSet<Id<Document>>>,
    /// The documents whose copy the store holds, which the home reads
    /// (`CHROME-529`).
    copies: RwSignal<HashSet<Id<Document>>>,
}

/// How many writes of the local store the browser has not finished.
enum InFlightWrites {}

impl NarrowCount for InFlightWrites {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("InFlightWrites");
}

/// Whether the store reloads the page once its writes landed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ReloadOnIdle {
    /// No change asks for a reload.
    No,
    /// A change of the interface language waits for its copy to land.
    Pending,
}

impl LocalStore {
    /// Wrap an open store: read back what the ledger knew before the
    /// reload, and ask the browser to keep the store (`RESID-020`).
    pub(crate) async fn open(
        store: PersistenceStore,
        to_logic: crate::outbox::ShellOutbox,
        vault: Vault,
        boot: Option<(DocType, Id<Document>)>,
        copies: RwSignal<HashSet<Id<Document>>>,
    ) -> Self {
        PersistenceStore::request_persistent();
        let mut ledger = StoreLedger::default();
        for (id, meta) in store.load_meta().await.unwrap_or_default() {
            ledger.restore(id, meta);
        }
        let this = Self {
            inner: Rc::new(Inner {
                store,
                ledger: RefCell::new(ledger),
                held: RefCell::new(Vec::new()),
                frames: Cell::new(Count::ZERO),
                to_logic,
                vault,
                queue: RefCell::new(SealQueue::default()),
                boot: Cell::new(boot),
                boot_identity: Cell::new(Identity::Pending),
                user: Cell::new(None),
                in_flight: Cell::new(Count::new(0)),
                reload: Cell::new(ReloadOnIdle::No),
                reloads: Cell::new(crate::platform::reload),
                acks: RefCell::new(Vec::new()),
                lost: RefCell::new(std::collections::HashSet::new()),
                copies,
            }),
        };
        this.publish_copies();
        this
    }

    /// Hand the home the documents whose copy the ledger counts, when they
    /// changed. A delta at each keystroke leaves the set as it was, so the
    /// home redraws nothing then.
    fn publish_copies(&self) {
        let held: HashSet<Id<Document>> = self.inner.ledger.borrow().copies().collect();
        self.inner.copies.maybe_update(|now| {
            let changed = *now != held;
            if changed {
                *now = held;
            }
            changed
        });
    }

    /// The store itself, for the reads and the trusted keys.
    pub(crate) fn store(&self) -> &PersistenceStore {
        &self.inner.store
    }

    /// A session of `user` holds the key: the page's document comes back
    /// from its copy, if the store holds one. Before it, the copy cannot
    /// open. A pin the session proves from now on is that user's, and the
    /// home counts only the copies that user sealed (`CHROME-529`).
    pub(crate) fn signed_in(&self, user: Id<User>) {
        self.inner.user.set(Some(user));
        self.inner.ledger.borrow_mut().signed_in(user);
        self.publish_copies();
        self.restore_boot();
    }

    /// Read the page's document back once a session holds the key and Logic
    /// adopted the document's session identity. The open waits for the kept
    /// pins of the signed-in user (`SYNC-244`), so it follows the session.
    /// A copy that reached Logic ahead of the identity would be shown, then
    /// rebuilt (`AUTHOR-027`), so the copy waits for the identity.
    fn restore_boot(&self) {
        if self.inner.user.get().is_none() || self.inner.boot_identity.get() == Identity::Pending {
            return;
        }
        if let Some((doc_type, document_id)) = self.inner.boot.take() {
            self.read_back(document_id, doc_type, ReadBack::Boot);
        }
    }

    /// Take one write or signal from Logic. A snapshot or a delta waits for
    /// its seal, and every write behind it waits its turn.
    pub(crate) fn apply(&self, id: Id<Document>, write: PersistWrite) {
        // The seal binds which row it is (`RESID-033`). Only a snapshot or a
        // delta asks for one.
        let row = match &write {
            PersistWrite::Delta(_) => DocumentRow::Delta,
            _ => DocumentRow::Snapshot,
        };
        let seal = self.inner.queue.borrow_mut().push(id, write);
        let Some((ticket, plaintext)) = seal else {
            self.flush();
            return;
        };
        let this = self.clone();
        self.inner
            .vault
            .seal(RowPlace::Document(id, row), plaintext, move |sealed| {
                if sealed.is_none() {
                    tracing::warn!("Persistence: no session seals the copy, the write is dropped");
                    this.inner.lost.borrow_mut().insert(id);
                }
                this.inner.queue.borrow_mut().sealed(ticket, sealed);
                this.flush();
            });
    }

    /// Perform the writes whose turn came.
    fn flush(&self) {
        let ready = self.inner.queue.borrow_mut().ready();
        for (id, write) in ready {
            self.land(id, write);
        }
    }

    /// Perform one write or signal, its row sealed.
    fn land(&self, id: Id<Document>, write: SealedWrite) {
        let observed = self.inner.ledger.borrow_mut().observe(id, &write);
        for gone in &observed.evict {
            self.inner.store.delete_snapshot(*gone);
        }
        self.publish_copies();
        if observed.record == RowChange::Changed
            && let Some(meta) = self.inner.ledger.borrow().meta(id)
        {
            self.inner.store.save_meta(id, &meta);
        }
        match write {
            PersistWrite::Snapshot(_) | PersistWrite::Delta(_) => {
                self.write(id, write, Attempt::First);
            }
            PersistWrite::Session { peer, nonce } => {
                self.inner.store.save_session(id, peer, nonce);
                if self.inner.boot.get().is_some_and(|(_, boot)| boot == id) {
                    self.inner.boot_identity.set(Identity::Adopted);
                    self.restore_boot();
                }
            }
            PersistWrite::ForgetSession { peer } => self.inner.store.forget_session(id, peer),
            // The relay holds every change: what the quota held back is a
            // copy it can serve again.
            PersistWrite::Sent => self.inner.held.borrow_mut().retain(|(held, _)| *held != id),
            // Read after every write queued before it, so the copy holds what
            // the document had when it left (`RESID-010`).
            PersistWrite::ReadBack { doc_type } => {
                self.read_back(id, doc_type, ReadBack::Requested);
            }
            // A pin no session's user owns has no row to take (`SYNC-244`).
            PersistWrite::KeepInviter(inviter) => match self.inner.user.get() {
                Some(user) => self.inner.store.save_inviter(user, id, &inviter),
                None => tracing::warn!("Persistence: no session names a user, the pin is dropped"),
            },
            // A kept log no session's user owns has no row to take
            // (`SYNC-290`).
            PersistWrite::KeepLog(kept) => match self.inner.user.get() {
                Some(user) => self.inner.store.save_kept_log(user, id, &kept),
                None => tracing::warn!("Persistence: no session names a user, the log is dropped"),
            },
            // The settings document of the session's user (`SETTINGS-031`).
            PersistWrite::KeepSettings => match self.inner.user.get() {
                Some(user) => self.inner.store.save_settings_document(user, id),
                None => tracing::warn!("Persistence: no session names a user, the name is dropped"),
            },
            PersistWrite::Shown | PersistWrite::Hidden => {}
            // Every write queued before it already left for the browser.
            PersistWrite::Reload => {
                self.inner.reload.set(ReloadOnIdle::Pending);
                self.reload_if_idle();
            }
            // Every write queued before it already left for the browser:
            // the answer waits until none is in flight (`BUS-048`).
            PersistWrite::Ack => {
                self.inner.acks.borrow_mut().push(id);
                self.answer_if_idle();
            }
            // The copy leaves whole, with what the quota held back of it
            // (`SYNC-233`).
            PersistWrite::Erase => {
                self.inner.held.borrow_mut().retain(|(held, _)| *held != id);
                self.inner.store.delete_snapshot(id);
            }
        }
    }

    /// Read the document's copy back, open it, and hand it to Logic. A copy
    /// with a row that does not open leaves the store, and Logic receives
    /// none (`RESID-027`). At boot, a store that holds no copy hands
    /// nothing: the open fetches the document anyway.
    fn read_back(&self, document_id: Id<Document>, doc_type: DocType, moment: ReadBack) {
        let this = self.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let store = &this.inner.store;
            let snapshot = store.load_snapshot(document_id).await.ok().flatten();
            let deltas = store.load_deltas(document_id).await.unwrap_or_default();
            let sessions = store.load_sessions(document_id).await.unwrap_or_default();
            let has_snapshot = snapshot.is_some();
            let rows: Vec<SealedRow> = snapshot
                .into_iter()
                .map(|sealed| (sealed, DocumentRow::Snapshot))
                .chain(
                    deltas
                        .into_iter()
                        .map(|sealed| (sealed, DocumentRow::Delta)),
                )
                .map(|(sealed, row)| SealedRow {
                    place: RowPlace::Document(document_id, row),
                    sealed,
                })
                .collect();
            if moment == ReadBack::Boot && rows.is_empty() {
                return;
            }
            let opened_by = this.clone();
            this.inner.vault.open(rows, move |opened| {
                // Each row moves out of its wrapper with no copy, once every
                // row opened. A row that did not open leaves the others under
                // their wrappers, which wipe them.
                let copy = opened.map(|rows| {
                    rows.into_iter().collect::<Option<Vec<_>>>().map(|rows| {
                        rows.into_iter()
                            .map(ambre_core::Confidential::<ambre_core::Plaintext>::into_plaintext)
                            .collect::<Vec<_>>()
                    })
                });
                let (snapshot, deltas, sessions) = match copy {
                    Some(Some(mut rows)) => {
                        let snapshot = has_snapshot.then(|| rows.remove(0));
                        (snapshot, rows, sessions)
                    }
                    Some(None) => {
                        tracing::warn!("Persistence: a copy did not open, it leaves the store");
                        opened_by.forget(document_id);
                        (None, Vec::new(), Vec::new())
                    }
                    // No session holds the key: the copy stays for the next.
                    None => (None, Vec::new(), Vec::new()),
                };
                if moment == ReadBack::Boot && snapshot.is_none() && deltas.is_empty() {
                    return;
                }
                opened_by
                    .inner
                    .to_logic
                    .send(LogicCommand::RestoreLocalSnapshot {
                        document_id,
                        doc_type,
                        snapshot: snapshot.map(Into::into),
                        deltas: deltas.into_iter().map(Into::into).collect(),
                        sessions,
                    });
            });
        });
    }

    /// Drop the document's copy from the store and from the ledger.
    fn forget(&self, id: Id<Document>) {
        self.inner.store.delete_snapshot(id);
        self.inner.ledger.borrow_mut().forget(id);
        self.publish_copies();
    }

    /// Try the held writes again, every [`RETRY_FRAMES`] frames.
    pub(crate) fn tick(&self) {
        let frames = self.inner.frames.get().incremented();
        if frames < RETRY_FRAMES {
            self.inner.frames.set(frames);
            return;
        }
        self.inner.frames.set(Count::ZERO);
        let held = std::mem::take(&mut *self.inner.held.borrow_mut());
        for (id, write) in held {
            self.write(id, write, Attempt::Held);
        }
    }

    /// Write a snapshot or a delta, and meet its outcome once it lands.
    fn write(&self, id: Id<Document>, write: SealedWrite, attempt: Attempt) {
        let landed = match &write {
            PersistWrite::Snapshot(bytes) => self.inner.store.save_snapshot(id, bytes),
            PersistWrite::Delta(bytes) => self.inner.store.save_delta(id, bytes),
            _ => return,
        };
        let this = self.clone();
        self.inner
            .in_flight
            .set(self.inner.in_flight.get().incremented());
        wasm_bindgen_futures::spawn_local(async move {
            let stored = landed.await;
            this.inner
                .in_flight
                .set(this.inner.in_flight.get().minus(Count::new(1)));
            match stored {
                Ok(Stored::Quota) => this.refused(id, write, attempt),
                Ok(Stored::Done) if attempt == Attempt::Held => this.resumed(id),
                Ok(Stored::Done) => {}
                Ok(Stored::Failed) | Err(_) => {
                    this.inner.lost.borrow_mut().insert(id);
                }
            }
            this.reload_if_idle();
            this.answer_if_idle();
        });
    }

    /// Reload the page once no write is in flight, if a change of the
    /// interface language asked for it (`SETTINGS-048`).
    fn reload_if_idle(&self) {
        if self.inner.reload.get() == ReloadOnIdle::Pending && self.inner.in_flight.get().is_zero()
        {
            self.inner.reload.set(ReloadOnIdle::No);
            (self.inner.reloads.get())();
        }
    }

    /// Answer each document whose answer waits, once no write is in flight:
    /// whether every write of it landed (`BUS-048`).
    fn answer_if_idle(&self) {
        if !self.inner.in_flight.get().is_zero() {
            return;
        }
        let acks = std::mem::take(&mut *self.inner.acks.borrow_mut());
        for document_id in acks {
            let outcome = if self.inner.lost.borrow_mut().remove(&document_id) {
                ambre_bus::StoreOutcome::Lost
            } else {
                ambre_bus::StoreOutcome::Landed
            };
            self.inner.to_logic.send(LogicCommand::Stored {
                document_id,
                outcome,
            });
        }
    }

    /// Meet a write the browser refused for its quota (`RESID-017`,
    /// `RESID-018`).
    fn refused(&self, id: Id<Document>, write: SealedWrite, attempt: Attempt) {
        let need = match &write {
            PersistWrite::Snapshot(bytes) | PersistWrite::Delta(bytes) => bytes.len(),
            _ => ambre_core::Count::<ambre_core::Octets>::new(0),
        };
        let decision = self.inner.ledger.borrow_mut().refused(
            id,
            need,
            if attempt == Attempt::First {
                QuotaAttempt::First
            } else {
                QuotaAttempt::Retried
            },
        );
        match decision {
            Refusal::Retry { evict } => {
                for gone in &evict {
                    self.inner.store.delete_snapshot(*gone);
                }
                self.publish_copies();
                self.write(id, write, Attempt::Retry);
            }
            Refusal::Full => {
                self.inner.lost.borrow_mut().insert(id);
                self.inner.held.borrow_mut().push((id, write));
                if attempt != Attempt::Held {
                    self.tell_logic(id, ambre_bus::StoreRoom::Full);
                }
            }
            Refusal::Drop => {
                self.inner.lost.borrow_mut().insert(id);
                tracing::warn!("Persistence: the quota dropped a copy the relay holds");
            }
        }
    }

    /// A held write landed: once none is left for its document, editing
    /// resumes (`RESID-018`).
    fn resumed(&self, id: Id<Document>) {
        if !self.inner.held.borrow().iter().any(|(held, _)| *held == id) {
            self.tell_logic(id, ambre_bus::StoreRoom::Free);
        }
    }

    /// Tell Logic whether the store refuses the document's unsent change.
    fn tell_logic(&self, document_id: Id<Document>, room: ambre_bus::StoreRoom) {
        let sent = self
            .inner
            .to_logic
            .send(LogicCommand::LocalStoreFull { document_id, room });
        if !sent.accepted() {
            tracing::warn!("Persistence: Logic did not take the store state");
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "local_store_tests.rs"]
mod tests;
