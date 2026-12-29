//! The link from the Logic thread to the local store.
//!
//! The Main thread opens the IndexedDB store, where the event loop is live.
//! Each user keeps a database of its own, named by the tag of the user. So
//! the store opens only once a session names its user (`RESID-037`). A
//! signed-out page reads no store. On open, the store restores the BOOT
//! document's snapshot (if any), so an edit survives a refresh without a
//! network round-trip. The frame loop drains the writes Logic emits into
//! it, and the TOFU pin reads and writes the same store.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ambre_bus::conduit::Receiver;
use ambre_bus::{DocType, RecordRow, RowLabel, RowPlace, SealedRow};
use ambre_core::id::{Document, Id, User};
use ambre_core::{FixedBytes, RowTag};
use ambre_logic::PersistWrite;
use ambre_logic::app::LogicCommand;
use ambre_logic::persistence::PersistenceStore;
use ambre_logic::store_rows;

use crate::host::DraftKeeper;
use crate::kept::{KeptInviters, KeptPins, Load, Proof};
use crate::local_store::LocalStore;
use crate::outbox::ShellOutbox;
use crate::vault::Vault;

/// Where the store stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Opening {
    /// No session named a user yet: the writes wait.
    Closed,
    /// The database of this user is open, or its open is still running.
    Opened(Id<User>),
    /// The store will never open on this page.
    Never,
}

/// What the store's open needs, held until a session names the user.
struct Pending {
    keeper: DraftKeeper,
    vault: Vault,
    boot_doc: Option<(DocType, Id<Document>)>,
    copies: leptos::prelude::RwSignal<std::collections::HashSet<Id<Document>>>,
}

/// The local store once open, and the writes that wait for it.
pub(crate) struct PersistLink {
    /// The store, `None` until it opens.
    store: Rc<RefCell<Option<LocalStore>>>,
    /// Where the store stands. Set to `Never` when it will never open, so
    /// the writes waiting for it go.
    state: Rc<Cell<Opening>>,
    /// What the open needs, taken by the first sign-in.
    pending: Option<Pending>,
    /// Logic -> Main, carrying document snapshots and deltas.
    writes: Receiver<(Id<Document>, PersistWrite)>,
    /// The writes the store has not taken yet.
    waiting: Vec<(Id<Document>, PersistWrite)>,
    to_logic: ShellOutbox,
    /// The inviters earlier opens proved, which the store reads back and an
    /// open's proof adds to (`SYNC-238`).
    kept: KeptInviters,
}

impl PersistLink {
    /// The link the frame loop drains. The store opens at the first
    /// sign-in, never before (`RESID-037`).
    pub(crate) fn open(
        keeper: DraftKeeper,
        to_logic: ShellOutbox,
        kept: KeptInviters,
        vault: Vault,
        boot_doc: Option<(DocType, Id<Document>)>,
        writes: Receiver<(Id<Document>, PersistWrite)>,
        copies: leptos::prelude::RwSignal<std::collections::HashSet<Id<Document>>>,
    ) -> Self {
        Self {
            store: Rc::new(RefCell::new(None)),
            state: Rc::new(Cell::new(Opening::Closed)),
            pending: Some(Pending {
                keeper,
                vault,
                boot_doc,
                copies,
            }),
            writes,
            waiting: Vec::new(),
            to_logic,
            kept,
        }
    }

    /// The store slot, `None` until the store opens.
    pub(crate) fn store(&self) -> Rc<RefCell<Option<LocalStore>>> {
        Rc::clone(&self.store)
    }

    /// Persist Logic -> local store. Writes wait here until the store is
    /// open: a delta dropped would be missing from every restore until the
    /// next snapshot. Best-effort; the put() commits as the event loop idles.
    pub(crate) fn drain(&mut self) {
        // A pin an open proved is the kept one from now on, before the store
        // takes it (`SYNC-238`). A pin the store holds asks no write.
        for (document_id, write) in self.writes.try_iter() {
            match write {
                PersistWrite::KeepInviter(pin)
                    if self.kept.keep(document_id, pin) == Proof::Held => {}
                PersistWrite::AccountInviters(pins) => {
                    let fresh = self.kept.keep_account(pins);
                    self.waiting.extend(
                        fresh
                            .iter()
                            .map(|(id, pin)| (*id, PersistWrite::KeepInviter(*pin))),
                    );
                    self.to_logic
                        .send(LogicCommand::AccountInviters { pins: fresh });
                }
                write => {
                    if let PersistWrite::KeepLog(log) = &write {
                        self.kept.keep_log(document_id, log.clone());
                    }
                    self.waiting.push((document_id, write));
                }
            }
        }
        if self.state.get() == Opening::Never {
            // A store that never opens holds no copy: each reopen waiting on
            // one is answered empty, and fetches from the relay (`RESID-012`).
            for (document_id, write) in self.waiting.drain(..) {
                match write {
                    PersistWrite::ReadBack { doc_type } => {
                        self.to_logic.send(LogicCommand::RestoreLocalSnapshot {
                            document_id,
                            doc_type,
                            snapshot: None,
                            deltas: Vec::new(),
                            sessions: Vec::new(),
                            read: ambre_bus::CopyRead::ToReopen,
                        });
                    }
                    // No write landed: the create opens nothing (`BUS-048`).
                    PersistWrite::Ack => {
                        self.to_logic.send(LogicCommand::Stored {
                            document_id,
                            outcome: ambre_bus::StoreOutcome::Lost,
                        });
                    }
                    _ => {}
                }
            }
        }
        if let Some(local) = self.store.borrow().as_ref() {
            local.tick();
            // Each write is sealed, then passes the store's ledger, which
            // keeps it within its budget and meets the quota (`RESID-002`,
            // `RESID-025`).
            for (document_id, write) in self.waiting.drain(..) {
                local.apply(document_id, write);
            }
        }
    }

    /// A session of `user` holds the key. The first sign-in of the page
    /// opens that user's database, which no other account reads
    /// (`RESID-040`). The store reads that user's kept pins, and no other
    /// user's (`SYNC-244`). The page's document then comes back from its
    /// copy.
    pub(crate) fn signed_in(&mut self, user: Id<User>) {
        match self.state.get() {
            Opening::Closed => {
                self.state.set(Opening::Opened(user));
                // A new user drops what the page held of another.
                let _ = self.kept.signed_in(user);
                if let Some(pending) = self.pending.take() {
                    self.open_for(user, pending);
                }
            }
            Opening::Opened(opened) if opened == user => {
                if self.kept.signed_in(user) == Load::Asked {
                    // The same user signs in again on this page: the worker
                    // forgot the session's logs, and memory holds them
                    // (`SYNC-290`).
                    send_kept_logs(&self.kept, &self.to_logic);
                    send_kept_pins(&self.kept, &self.to_logic);
                }
                if let Some(local) = self.store.borrow().as_ref() {
                    local.signed_in(user);
                }
            }
            // Another account on this page writes into no database: its
            // own opens at the next page, and the first one's stays whole.
            Opening::Opened(_) => {
                tracing::warn!("Persistence: another account signed in, the store closes");
                self.state.set(Opening::Never);
                *self.store.borrow_mut() = None;
                self.read_nothing(user);
            }
            Opening::Never => self.read_nothing(user),
        }
    }

    /// No store answers for `user`: a new user reads no kept record, and
    /// the same user's logs go again from memory (`SYNC-290`).
    fn read_nothing(&self, user: Id<User>) {
        match self.kept.signed_in(user) {
            Load::Needed => {
                self.kept.read(user, Vec::new());
                no_kept_settings(&self.to_logic);
            }
            Load::Asked => send_kept_logs(&self.kept, &self.to_logic),
        }
    }

    /// Open the database of `user`: tag the user, open its database, read
    /// its kept records, then hand the drafts and the copies their store.
    fn open_for(&self, user: Id<User>, pending: Pending) {
        let Pending {
            keeper,
            vault,
            boot_doc,
            copies,
        } = pending;
        let slot = Rc::clone(&self.store);
        let state = Rc::clone(&self.state);
        let kept = self.kept.clone();
        let to_logic = self.to_logic.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let user_tag = vault
                .tagged(vec![RowLabel::User])
                .await
                .and_then(|tags| tags.first().copied());
            let opened = match user_tag {
                Some(tag) => PersistenceStore::open(&tag)
                    .await
                    .map_err(|_| "open channel dropped".to_owned())
                    .and_then(|opened| opened)
                    .map(|store| (tag, store)),
                None => Err("no session tags the user".to_owned()),
            };
            let (user_tag, store) = match opened {
                Ok(opened) => opened,
                Err(e) => {
                    tracing::warn!("Persistence: store unavailable ({e})");
                    state.set(Opening::Never);
                    kept.read(user, Vec::new());
                    no_kept_settings(&to_logic);
                    return;
                }
            };
            crate::platform::keep_word(LAST_STORE_KEY, &user_tag.to_hex());
            // The opens wait for the pins earlier sessions of the user
            // proved, so they are read before anything else (`SYNC-240`).
            read_kept(&store, user_tag, user, &kept, &to_logic, &vault).await;
            if state.get() != Opening::Opened(user) {
                return;
            }
            keeper.store_opened(store.clone());
            let local = LocalStore::open(store, to_logic, vault, user_tag, boot_doc, copies).await;
            local.signed_in(user);
            if state.get() == Opening::Opened(user) {
                *slot.borrow_mut() = Some(local);
            }
        });
    }
}

/// localStorage key of the tag of the user whose database opened last. The
/// tag names no account (`RESID-037`).
const LAST_STORE_KEY: ambre_core::StaticKey<ambre_core::StorageKeys> =
    ambre_core::StaticKey::new("ambre.store.last");

/// Erases the database this device opened last, whose account is deleted.
/// No key is left at that point, so the tag is read from the device
/// (`RESID-051`).
pub(crate) async fn erase_last_store() {
    let tag = crate::platform::stored_word(LAST_STORE_KEY)
        .and_then(|tag| FixedBytes::<RowTag>::from_hex(&tag).ok());
    if let Some(tag) = tag {
        PersistenceStore::erase(&tag).await;
    }
}

/// Erases it again on the page that boots next, once the tab that held the
/// database is gone, then forgets it.
pub(crate) async fn finish_erase() {
    erase_last_store().await;
    crate::platform::forget_word(LAST_STORE_KEY);
}

/// Reads the kept logs, the kept pins and the settings document of `user`,
/// each sealed with the document it names (`RESID-036`). Each log goes to
/// the Sync worker before the pins release any open. Every open of the
/// session then walks from the head an earlier session kept (`SYNC-240`,
/// `SYNC-290`). A record that does not open leaves the store.
async fn read_kept(
    store: &PersistenceStore,
    user_tag: FixedBytes<RowTag>,
    user: Id<User>,
    kept: &KeptInviters,
    to_logic: &ShellOutbox,
    vault: &Vault,
) {
    let mut records: Vec<(RecordRow, FixedBytes<RowTag>, _)> = Vec::new();
    for row in [RecordRow::KeptLog, RecordRow::Inviter] {
        let rows = store.load_records(row).await.unwrap_or_default();
        records.extend(rows.into_iter().map(|(tag, sealed)| (row, tag, sealed)));
    }
    if let Some(sealed) = store
        .load_record(RecordRow::Settings, &user_tag)
        .await
        .ok()
        .flatten()
    {
        records.push((RecordRow::Settings, user_tag, sealed));
    }
    let places: Vec<(RecordRow, FixedBytes<RowTag>)> =
        records.iter().map(|(row, tag, _)| (*row, *tag)).collect();
    let rows = records
        .into_iter()
        .map(|(row, tag, sealed)| SealedRow {
            place: RowPlace::Record(row, tag),
            sealed,
        })
        .collect();
    // No session opens them: they stay for the next, and this one reads none.
    let opened = vault.opened(rows).await;
    let mut logs = Vec::new();
    let mut pins = Vec::new();
    let mut settings = None;
    for ((row, tag), plain) in places.into_iter().zip(opened.into_iter().flatten()) {
        let plain = plain.as_ref();
        let document_id = match row {
            RecordRow::KeptLog => plain
                .and_then(store_rows::read_kept_log_row)
                .map(|(id, log)| {
                    logs.push((id, log));
                    id
                }),
            RecordRow::Inviter => plain
                .and_then(store_rows::read_inviter_row)
                .map(|(id, pin)| {
                    pins.push((id, pin));
                    id
                }),
            RecordRow::Settings => {
                settings = plain.and_then(store_rows::read_settings_row);
                settings
            }
            RecordRow::Ledger | RecordRow::Pin | RecordRow::Session => None,
        };
        match document_id {
            Some(id) if row != RecordRow::Settings => {
                vault.with_book(|book| book.learn(RowLabel::Document(id), tag));
            }
            Some(_) => {}
            None => store.delete_record(row, &tag),
        }
    }
    kept.read_logs(user, logs);
    send_kept_logs(kept, to_logic);
    kept.read(user, pins);
    send_kept_pins(kept, to_logic);
    // The settings document this device opened before waits on no other
    // read, and the relay's answer waits on it (`SETTINGS-031`).
    to_logic.send(LogicCommand::KeptSettings {
        document_id: settings,
    });
}

/// Tells Logic that no store answers which settings document this device
/// kept, so the relay's answer opens (`SETTINGS-031`).
fn no_kept_settings(to_logic: &ShellOutbox) {
    to_logic.send(LogicCommand::KeptSettings { document_id: None });
}

/// Tells Logic each pin this device kept, so an account that holds none of
/// them takes those of its documents (`SYNC-429`).
fn send_kept_pins(kept: &KeptInviters, to_logic: &ShellOutbox) {
    if let KeptPins::Ready(pins) = kept.every()
        && !pins.is_empty()
    {
        to_logic.send(LogicCommand::DeviceInviters { pins });
    }
}

/// Sends every kept log of the session's user to the Sync worker, then a
/// read of the document list behind them (`SYNC-336`).
fn send_kept_logs(kept: &KeptInviters, to_logic: &ShellOutbox) {
    for command in kept.log_commands() {
        to_logic.send(command);
    }
}
