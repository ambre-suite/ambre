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
//!
//! The store is the database of the session's user alone (`RESID-037`).
//! Each row key holds the tag of its document, which the worker derives.
//! So a write waits for the tag as it waits for its seal (`RESID-036`). The
//! ledger, the inviters, the logs and the settings document are records
//! sealed with the document they name.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ambre_bus::{
    Confidential, DocType, DocumentRow, Plaintext, RecipientKeys, RecordRow, RowLabel, RowPlace,
    SealedRow,
};
use ambre_core::id::{Document, Id, User};
use ambre_core::{Count, FixedBytes, NarrowCount, RowTag, Seq, SeqKind};
use ambre_logic::app::LogicCommand;
use ambre_logic::persistence::{Commit, Keep, PersistenceStore, Stored};
use ambre_logic::seal_queue::SealQueue;
use ambre_logic::store_ledger::{QuotaAttempt, Refusal, RowChange, StoreLedger};
use ambre_logic::store_rows::{self, TagQueue};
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

/// The number of a ledger row on its way to its seal, issued going up by
/// one. A row that is no longer the latest of its document lands nothing,
/// so a copy that left meanwhile leaves no ledger row behind.
enum LedgerSeals {}

impl SeqKind for LedgerSeals {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("LedgerSeal");
}

/// The store, its ledger and the writes the quota holds back.
#[derive(Clone)]
pub(crate) struct LocalStore {
    inner: Rc<Inner>,
}

struct Inner {
    store: PersistenceStore,
    /// The tag of the session's user, which names its database and keys its
    /// settings record (`RESID-037`).
    user_tag: FixedBytes<RowTag>,
    ledger: RefCell<StoreLedger>,
    /// The writes Logic sent, each waiting for the tag of its document
    /// (`RESID-036`).
    untagged: RefCell<TagQueue<(Id<Document>, PersistWrite)>>,
    /// The latest ledger row of each document on its way to its seal.
    ledger_seals: RefCell<HashMap<Id<Document>, Seq<LedgerSeals>>>,
    /// The number the next ledger row takes.
    next_ledger_seal: Cell<Seq<LedgerSeals>>,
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
    /// The user the session names, `None` until [`LocalStore::signed_in`].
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
    /// Wrap the open database of the user tagged `user_tag`. Read back what
    /// the ledger knew before the reload, and ask the browser to keep the
    /// store (`RESID-020`). Each ledger row opens through the worker and
    /// names its document (`RESID-036`). A row that does not open leaves.
    pub(crate) async fn open(
        store: PersistenceStore,
        to_logic: crate::outbox::ShellOutbox,
        vault: Vault,
        user_tag: FixedBytes<RowTag>,
        boot: Option<(DocType, Id<Document>)>,
        copies: RwSignal<HashSet<Id<Document>>>,
    ) -> Self {
        PersistenceStore::request_persistent();
        let mut ledger = StoreLedger::default();
        let records = store
            .load_records(RecordRow::Ledger)
            .await
            .unwrap_or_default();
        let tags: Vec<FixedBytes<RowTag>> = records.iter().map(|(tag, _)| *tag).collect();
        let rows = records
            .into_iter()
            .map(|(tag, sealed)| SealedRow {
                place: RowPlace::Record(RecordRow::Ledger, tag),
                sealed,
            })
            .collect();
        let opened = vault.opened(rows).await;
        for (tag, row) in tags.iter().zip(opened.unwrap_or_default()) {
            match row.as_ref().and_then(store_rows::read_ledger_row) {
                Some((id, meta)) => {
                    vault.with_book(|book| book.learn(RowLabel::Document(id), *tag));
                    ledger.restore(id, meta);
                }
                None => store.delete_record(RecordRow::Ledger, tag),
            }
        }
        let this = Self {
            inner: Rc::new(Inner {
                store,
                user_tag,
                ledger: RefCell::new(ledger),
                untagged: RefCell::new(TagQueue::default()),
                ledger_seals: RefCell::new(HashMap::new()),
                next_ledger_seal: Cell::new(Seq::default()),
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

    /// A session of `user` holds the key: the page's document comes back
    /// from its copy, if the store holds one. Before it, the copy cannot
    /// open. The home counts only the copies that user sealed
    /// (`CHROME-529`).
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

    /// Take one write or signal from Logic. It waits for the tag of its
    /// document behind every write before it (`RESID-036`). A snapshot or a
    /// delta then waits for its seal, and every write behind it waits its
    /// turn.
    pub(crate) fn apply(&self, id: Id<Document>, write: PersistWrite) {
        self.inner
            .untagged
            .borrow_mut()
            .push(RowLabel::Document(id), (id, write));
        self.pump();
    }

    /// Ask the tags the waiting writes lack, in one request, and pass on
    /// each write whose turn came. A locked answer asks again at the next
    /// [`LocalStore::tick`].
    fn pump(&self) {
        let vault = &self.inner.vault;
        let ask = vault.with_book(|book| self.inner.untagged.borrow_mut().to_ask(book));
        if !ask.is_empty() {
            let this = self.clone();
            vault.tag(ask.clone(), move |tags| {
                let answered = tags.is_some();
                this.inner
                    .vault
                    .with_book(|book| this.inner.untagged.borrow_mut().answered(ask, tags, book));
                if answered {
                    this.pump();
                }
            });
        }
        let ready = vault.with_book(|book| self.inner.untagged.borrow_mut().ready(book));
        for (_, (id, write)) in ready {
            self.enqueue(id, write);
        }
    }

    /// Queue one write whose tag is known behind its seal.
    fn enqueue(&self, id: Id<Document>, write: PersistWrite) {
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

    /// The tag of a document whose write passed the queue, or whose ledger
    /// row the boot read.
    fn tag_of(&self, id: Id<Document>) -> Option<FixedBytes<RowTag>> {
        let tag = self.inner.vault.known_tag(&RowLabel::Document(id));
        if tag.is_none() {
            tracing::warn!("Persistence: a document has no tag on this page");
        }
        tag
    }

    /// Delete the copy of `id`, if the page holds its tag.
    fn delete_copy(&self, id: Id<Document>) {
        self.inner.ledger_seals.borrow_mut().remove(&id);
        if let Some(tag) = self.tag_of(id) {
            self.inner.store.delete_snapshot(&tag);
        }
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
            self.delete_copy(*gone);
        }
        self.publish_copies();
        let Some(tag) = self.tag_of(id) else {
            return;
        };
        if observed.record == RowChange::Changed
            && let Some(meta) = self.inner.ledger.borrow().meta(id)
        {
            self.save_ledger(id, tag, store_rows::ledger_row(id, &meta));
        }
        match write {
            PersistWrite::Snapshot(_) | PersistWrite::Delta(_) => {
                self.write(id, write, Attempt::First);
            }
            PersistWrite::Session { peer, nonce } => {
                self.keep_session(id, tag, peer, nonce);
            }
            PersistWrite::ForgetSession { peer } => self.forget_session(id, tag, peer),
            // The relay holds every change: what the quota held back is a
            // copy it can serve again.
            PersistWrite::Sent => self.inner.held.borrow_mut().retain(|(held, _)| *held != id),
            // Read after every write queued before it, so the copy holds what
            // the document had when it left (`RESID-010`).
            PersistWrite::ReadBack { doc_type } => {
                self.read_back(id, doc_type, ReadBack::Requested);
            }
            // The database is the user's own, so the pin is that user's
            // (`SYNC-244`). A row there stays (`SYNC-239`).
            PersistWrite::KeepInviter(inviter) => self.keep_record(
                RecordRow::Inviter,
                tag,
                store_rows::inviter_row(id, &inviter),
                Keep::First,
            ),
            // A later head replaces the row (`SYNC-290`).
            PersistWrite::KeepLog(kept) => match store_rows::kept_log_row(id, &kept) {
                Some(row) => self.keep_record(RecordRow::KeptLog, tag, row, Keep::Latest),
                None => tracing::warn!("Persistence: a kept log does not encode"),
            },
            // The settings document of the session's user (`SETTINGS-031`),
            // keyed by the user's tag.
            PersistWrite::KeepSettings => self.keep_record(
                RecordRow::Settings,
                self.inner.user_tag,
                store_rows::settings_row(id),
                Keep::First,
            ),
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
                self.delete_copy(id);
            }
        }
    }

    /// Seal the session `peer` opened on `id` with `nonce`, and write it under
    /// the tag of the document and of the session (`RESID-044`). At the boot
    /// document, the copy comes back once the row is written.
    fn keep_session(
        &self,
        id: Id<Document>,
        tag: FixedBytes<RowTag>,
        peer: ambre_core::PeerId,
        nonce: FixedBytes<ambre_core::SessionNonce>,
    ) {
        let boot = self.inner.boot.get().is_some_and(|(_, boot)| boot == id);
        let this = self.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let session = this
                .inner
                .vault
                .tagged(vec![RowLabel::Session(id, peer)])
                .await
                .and_then(|tags| tags.first().copied());
            let then = this.clone();
            let written = move |sealed: Option<ambre_core::Payload<ambre_core::SealedRowBytes>>| {
                match (session, sealed) {
                    (Some(session), Some(sealed)) => {
                        then.inner.store.save_session(&tag, &session, &sealed);
                    }
                    _ => tracing::warn!("Persistence: no session seals a session row"),
                }
                if boot {
                    then.inner.boot_identity.set(Identity::Adopted);
                    then.restore_boot();
                }
            };
            this.inner.vault.seal(
                RowPlace::Record(RecordRow::Session, tag),
                store_rows::session_row(peer, &nonce),
                written,
            );
        });
    }

    /// Drop the session row of `peer` on `id`: the relay holds the session
    /// whole.
    fn forget_session(&self, id: Id<Document>, tag: FixedBytes<RowTag>, peer: ambre_core::PeerId) {
        let this = self.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let session = this
                .inner
                .vault
                .tagged(vec![RowLabel::Session(id, peer)])
                .await
                .and_then(|tags| tags.first().copied());
            if let Some(session) = session {
                this.inner.store.forget_session(&tag, &session);
            }
        });
    }

    /// Seal `plaintext` as the record `row` under `tag`, and write it once
    /// sealed. A record no session seals is dropped.
    fn keep_record(
        &self,
        row: RecordRow,
        tag: FixedBytes<RowTag>,
        plaintext: Confidential<Plaintext>,
        keep: Keep,
    ) {
        let store = self.inner.store.clone();
        self.inner.vault.seal(
            RowPlace::Record(row, tag),
            plaintext,
            move |sealed| match sealed {
                Some(sealed) => store.put_record(row, &tag, &sealed, keep),
                None => tracing::warn!("Persistence: no session seals the {row:?} record"),
            },
        );
    }

    /// Seal and write the ledger row of `id`. Only the latest row of a
    /// document lands, and none once its copy left.
    fn save_ledger(&self, id: Id<Document>, tag: FixedBytes<RowTag>, row: Confidential<Plaintext>) {
        let number = self.inner.next_ledger_seal.get().next();
        self.inner.next_ledger_seal.set(number);
        self.inner.ledger_seals.borrow_mut().insert(id, number);
        let this = self.clone();
        self.inner.vault.seal(
            RowPlace::Record(RecordRow::Ledger, tag),
            row,
            move |sealed| {
                let latest = this.inner.ledger_seals.borrow().get(&id) == Some(&number);
                if !latest {
                    return;
                }
                this.inner.ledger_seals.borrow_mut().remove(&id);
                if let Some(sealed) = sealed {
                    this.inner
                        .store
                        .put_record(RecordRow::Ledger, &tag, &sealed, Keep::Latest);
                }
            },
        );
    }

    /// Pin `keys` for the contact `user`, sealed under the tag of that
    /// contact (`RESID-038`). Answers once the pin is durable, or lost: the
    /// invite it vouches for leaves after it (`CHROME-052`).
    pub(crate) async fn save_pin(&self, user: Id<User>, keys: &RecipientKeys) -> Commit {
        let vault = &self.inner.vault;
        let Some(tag) = vault
            .tagged(vec![RowLabel::Contact(user)])
            .await
            .and_then(|tags| tags.first().copied())
        else {
            tracing::warn!("Persistence: no session tags the pin, it is dropped");
            return Commit::Lost;
        };
        let place = RowPlace::Record(RecordRow::Pin, tag);
        let Some(sealed) = vault.sealed(place, store_rows::pin_row(keys)).await else {
            tracing::warn!("Persistence: no session seals the pin, it is dropped");
            return Commit::Lost;
        };
        self.inner
            .store
            .put_record_committed(RecordRow::Pin, &tag, &sealed, Keep::Latest)
            .await
            .unwrap_or(Commit::Lost)
    }

    /// The keys pinned for the contact `user`, or `None` for no pin, a pin
    /// that does not open, or a locked store (`RESID-038`).
    pub(crate) async fn load_pin(&self, user: Id<User>) -> Option<RecipientKeys> {
        let vault = &self.inner.vault;
        let tags = vault.tagged(vec![RowLabel::Contact(user)]).await?;
        let tag = *tags.first()?;
        let sealed = self
            .inner
            .store
            .load_record(RecordRow::Pin, &tag)
            .await
            .ok()
            .flatten()?;
        let row = SealedRow {
            place: RowPlace::Record(RecordRow::Pin, tag),
            sealed,
        };
        let opened = vault.opened(vec![row]).await?;
        opened
            .into_iter()
            .next()
            .flatten()
            .as_ref()
            .and_then(store_rows::read_pin_row)
    }

    /// Read the document's copy back, open it, and hand it to Logic. A copy
    /// with a row that does not open leaves the store, and Logic receives
    /// none (`RESID-027`). At boot, a store that holds no copy hands
    /// nothing: the open fetches the document anyway.
    fn read_back(&self, document_id: Id<Document>, doc_type: DocType, moment: ReadBack) {
        let this = self.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let store = &this.inner.store;
            let tag = this
                .inner
                .vault
                .tagged(vec![RowLabel::Document(document_id)])
                .await
                .and_then(|tags| tags.first().copied());
            let (snapshot, deltas, sessions) = match tag {
                Some(tag) => (
                    store.load_snapshot(&tag).await.ok().flatten(),
                    store.load_deltas(&tag).await.unwrap_or_default(),
                    store.load_sessions(&tag).await.unwrap_or_default(),
                ),
                None => (None, Vec::new(), Vec::new()),
            };
            let has_snapshot = snapshot.is_some();
            let session_rows = sessions.len();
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
            // The session rows open last, each at its place (`RESID-044`).
            let mut rows = rows;
            if let Some(tag) = tag {
                rows.extend(sessions.into_iter().map(|sealed| SealedRow {
                    place: RowPlace::Record(RecordRow::Session, tag),
                    sealed,
                }));
            }
            let opened_by = this.clone();
            this.inner.vault.open(rows, move |opened| {
                // A session row that does not open is no session: the copy
                // keeps the others.
                let (opened, sessions) = match opened {
                    Some(mut rows) => {
                        let at = rows.len().saturating_sub(session_rows);
                        let sessions = rows
                            .split_off(at)
                            .into_iter()
                            .flatten()
                            .filter_map(|row| store_rows::read_session_row(&row))
                            .collect::<Vec<_>>();
                        (Some(rows), sessions)
                    }
                    None => (None, Vec::new()),
                };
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
        self.delete_copy(id);
        self.inner.ledger.borrow_mut().forget(id);
        self.publish_copies();
    }

    /// Ask again the tags a locked answer left, and try the held writes
    /// again, every [`RETRY_FRAMES`] frames.
    pub(crate) fn tick(&self) {
        self.pump();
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
        let Some(tag) = self.tag_of(id) else {
            self.inner.lost.borrow_mut().insert(id);
            return;
        };
        let landed = match &write {
            PersistWrite::Snapshot(bytes) => self.inner.store.save_snapshot(&tag, bytes),
            PersistWrite::Delta(bytes) => self.inner.store.save_delta(&tag, bytes),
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
                    self.delete_copy(*gone);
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
