//! IndexedDB-backed persistence for Loro CRDT snapshots and deltas.
//!
//! Keeps a full Loro snapshot per document, and the deltas written since it.
//! An edit then survives a refresh straight from local storage
//! (offline-first), independent of the network. A keystroke appends its delta; a snapshot
//! replaces the document's row and drops the deltas it covers.
//!
//! Threading: every IndexedDB operation is async and resolves through a JS
//! callback, which only fires when an event loop is idle. The Logic thread
//! parks on its doorbell (Atomics-backed) and therefore starves its own event
//! loop. The store is owned and driven by the **Main thread** instead (see
//! `ambre-app`). Logic exports snapshot bytes over an `ambre_bus::conduit`
//! queue, and the Main thread persists them here. Reads/opens return a
//! one-shot receiver the Main thread awaits (never blocking the page).

use js_sys::Uint8Array;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{IdbDatabase, IdbOpenDbRequest, IdbTransactionMode};

use std::cell::RefCell;
use std::rc::Rc;

use ambre_bus::DraftKey;
use ambre_core::id::{Document, Id, User};
use ambre_core::{
    FixedBytes, OpenRange, Payload, SealedRowBytes, SessionNonce, Version, VersionKind,
};
use futures_channel::oneshot;

use crate::store_ledger::Meta;

// layout-exception: the browser-storage rule admits this one file of the crate
// (`UI-THREAD-004`). Each method left here reaches IndexedDB, so none can move.

/// The answer of one request, sent by whichever callback fires first.
mod answer;
/// The name, the version and the object stores of the local store.
mod schema;

use answer::answer;
use schema::{DB_NAME, DB_VERSION, IdbShape, IdbStore, pinned_keys, session_of};

/// The name of a database the store opens: the production one, or the one a
/// test opens apart. It lives beside the one call that opens it, so its
/// field stays private to this module and to the schema below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DbName<'a>(&'a str);

/// The key of one row, as IndexedDB holds it: text. Each constructor names
/// what the row belongs to, so a user's key never stands for a document's.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct IdbKey(String);

impl IdbKey {
    /// A document's row: its id as 32 lowercase hex digits.
    fn document(id: Id<Document>) -> Self {
        Self(id.to_simple())
    }

    /// A user's row: its id as 32 lowercase hex digits.
    fn user(id: Id<User>) -> Self {
        Self(id.to_simple())
    }

    /// The row of the inviter `user` kept for `document` (`SYNC-238`,
    /// `SYNC-244`). It starts with the prefix `inviter:`, which no user's 32
    /// hex digits start with. The user's key, a colon and the document's key
    /// follow.
    /// [`IdbKey::inviters`] and [`IdbKey::inviter_of`] read the same prefix.
    fn inviter(user: Id<User>, document: Id<Document>) -> Self {
        Self(format!(
            "inviter:{}:{}",
            Self::user(user),
            Self::document(document)
        ))
    }

    /// Every key [`IdbKey::inviter`] writes for `user`, and no other: from
    /// the prefix up to the character after its last colon. A row an older
    /// build keyed by the document alone falls outside every user's range.
    fn inviters(user: Id<User>) -> Result<web_sys::IdbKeyRange, JsValue> {
        let user = Self::user(user);
        web_sys::IdbKeyRange::bound(
            &JsValue::from_str(&format!("inviter:{user}:")),
            &JsValue::from_str(&format!("inviter:{user};")),
        )
    }

    /// The document whose kept inviter IndexedDB keyed `key` for `user`, as
    /// [`IdbKey::inviter`] wrote it. `None` for any other key, another
    /// user's included.
    fn inviter_of(user: Id<User>, key: &JsValue) -> Option<Id<Document>> {
        let text = key.as_string()?;
        let rest = text.strip_prefix("inviter:")?;
        let rest = rest.strip_prefix(Self::user(user).0.as_str())?;
        Self::document_of(rest.strip_prefix(':')?)
    }

    /// The row of the settings document `user` opened on this device
    /// (`SETTINGS-031`). Its prefix `settings:` starts no user's 32 hex
    /// digits, as [`IdbKey::inviter`] states.
    fn settings(user: Id<User>) -> Self {
        Self(format!("settings:{}", Self::user(user)))
    }

    /// The row of the log `user` kept for `document` (`SYNC-290`). It
    /// starts with the prefix `log:`, which no user's 32 hex digits start
    /// with, as [`IdbKey::inviter`] does.
    fn kept_log(user: Id<User>, document: Id<Document>) -> Self {
        Self(format!(
            "log:{}:{}",
            Self::user(user),
            Self::document(document)
        ))
    }

    /// Every key [`IdbKey::kept_log`] writes for `user`, and no other.
    fn kept_logs(user: Id<User>) -> Result<web_sys::IdbKeyRange, JsValue> {
        let user = Self::user(user);
        web_sys::IdbKeyRange::bound(
            &JsValue::from_str(&format!("log:{user}:")),
            &JsValue::from_str(&format!("log:{user};")),
        )
    }

    /// The document whose kept log IndexedDB keyed `key` for `user`, as
    /// [`IdbKey::kept_log`] wrote it. `None` for any other key.
    fn kept_log_of(user: Id<User>, key: &JsValue) -> Option<Id<Document>> {
        let text = key.as_string()?;
        let rest = text.strip_prefix("log:")?;
        let rest = rest.strip_prefix(Self::user(user).0.as_str())?;
        Self::document_of(rest.strip_prefix(':')?)
    }

    /// A key no other delta of `document` holds. It is the document's key,
    /// then the time and a counter for this page. A random draw last parts
    /// another tab writing in the same millisecond.
    fn fresh_delta(document: Id<Document>) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let count = NEXT.fetch_add(1, Ordering::Relaxed);
        let now = js_sys::Date::now() as u64;
        let draw = (js_sys::Math::random() * f64::from(u32::MAX)) as u32;
        let document = Self::document(document);
        Self(format!("{document}:{now:015}:{count:010}:{draw:08x}"))
    }

    /// The row of one session of `peer` on `document`.
    fn session(document: Id<Document>, peer: ambre_core::PeerId) -> Self {
        Self(format!("{}:{peer}", Self::document(document)))
    }

    /// The document whose row IndexedDB keyed `text`, as
    /// [`IdbKey::document`] wrote it. `None` for any other text.
    fn document_of(text: &str) -> Option<Id<Document>> {
        if text.len() != 32 {
            return None;
        }
        Id::<Document>::parse_str(text).ok()
    }

    /// The key, for the call into IndexedDB.
    fn to_js(&self) -> JsValue {
        JsValue::from_str(&self.0)
    }
}

impl std::fmt::Display for IdbKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// How one write ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    /// The transaction committed.
    Done,
    /// The browser refused it for its quota (`RESID-017`).
    Quota,
    /// It failed for any other reason. The write is lost, and logged.
    Failed,
}

/// Whether a write meant to outlive the page committed.
///
/// It does not reuse [`Stored`]: it answers on the transaction's commit, not
/// on the request's success. A caller about to leave the page acts on landed
/// or lost alone, and a quota refusal is lost all the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commit {
    /// The write failed, or its transaction aborted: the bytes are not there.
    Lost,
    /// The transaction committed: the bytes are durable.
    Landed,
}

/// An open IndexedDB handle for persisting document CRDT snapshots.
///
/// Created once per session via [`open`](PersistenceStore::open). The database
/// and its object store are created on first visit. All operations are async.
#[derive(Clone)]
pub struct PersistenceStore {
    db: IdbDatabase,
}

impl PersistenceStore {
    /// Open the database, creating the object store on first visit.
    ///
    /// Returns a one-shot receiver resolving once to the store (or an error
    /// string). The caller awaits it on the Main thread.
    pub fn open() -> oneshot::Receiver<Result<Self, String>> {
        Self::open_named(DB_NAME)
    }

    /// Open a named database at [`DB_VERSION`], running the shared upgrade path.
    /// [`open`](Self::open) uses the production [`DB_NAME`]; tests pass a unique
    /// name so each runs against an isolated database.
    fn open_named(db_name: DbName<'_>) -> oneshot::Receiver<Result<Self, String>> {
        Self::open_at(db_name, DB_VERSION)
    }

    /// Open a named database at a given version. Only a test passes a version
    /// other than [`DB_VERSION`], to run the upgrade a later version runs.
    fn open_at(
        db_name: DbName<'_>,
        version: Version<IdbShape>,
    ) -> oneshot::Receiver<Result<Self, String>> {
        let (tx, rx) = answer();

        let factory = match web_sys::window().and_then(|w| w.indexed_db().ok().flatten()) {
            Some(f) => f,
            None => {
                tx.send(Err("IndexedDB unavailable".into()));
                return rx;
            }
        };

        let open_request: IdbOpenDbRequest = match factory.open_with_u32(db_name.0, version.get()) {
            Ok(req) => req,
            Err(e) => {
                tx.send(Err(format!("open request failed: {e:?}")));
                return rx;
            }
        };

        // Create the object stores during upgrade (first visit or version bump).
        // A bump fires the upgrade on a database that already holds stores, so
        // each store is created only if it does not already exist. Calling
        // `create_object_store` for a store that exists throws
        // `ConstraintError` and aborts the whole upgrade transaction.
        let on_upgrade = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            if let Some(db) = request_database(&event) {
                let existing = db.object_store_names();
                for store in IdbStore::ALL {
                    if !existing.contains(store.name()) {
                        let _ = db.create_object_store(store.name());
                    }
                }
            }
        });
        open_request.set_onupgradeneeded(Some(on_upgrade.as_ref().unchecked_ref()));
        on_upgrade.forget();

        // Resolve on success with the open database.
        let tx_ok = tx.clone();
        let on_success = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            match request_database(&event) {
                Some(db) => {
                    tx_ok.send(Ok(Self { db }));
                }
                None => {
                    tx_ok.send(Err("open succeeded but no database".into()));
                }
            }
        });
        open_request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
        on_success.forget();

        // Resolve on error.
        let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
            tx.send(Err("IndexedDB open error".into()));
        });
        open_request.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_error.forget();

        rx
    }

    /// Save a document's CRDT snapshot.
    ///
    /// Stores `snapshot` under `document_id` in the "snapshots" store. The
    /// same transaction drops the document's deltas: the snapshot was exported
    /// after every one of them, so it holds them all. The transaction
    /// auto-commits when the Main thread returns to its event loop. The
    /// receiver says how it ended, so a quota refusal can be met (`RESID-017`).
    pub fn save_snapshot(
        &self,
        document_id: Id<Document>,
        snapshot: &Payload<SealedRowBytes>,
    ) -> oneshot::Receiver<Stored> {
        outcome(self.write_snapshot(document_id, snapshot))
    }

    /// Append one delta to a document's log.
    ///
    /// The next [`save_snapshot`](Self::save_snapshot) folds it away. The
    /// receiver says how the write ended.
    pub fn save_delta(
        &self,
        document_id: Id<Document>,
        delta: &Payload<SealedRowBytes>,
    ) -> oneshot::Receiver<Stored> {
        let key = IdbKey::fresh_delta(document_id);
        let txn = match self
            .db
            .transaction_with_str_and_mode(IdbStore::Deltas.name(), IdbTransactionMode::Readwrite)
        {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!("Persistence: delta txn failed for {key}: {e:?}");
                return outcome(None);
            }
        };
        let Ok(store) = txn.object_store(IdbStore::Deltas.name()) else {
            return outcome(None);
        };
        if let Err(e) =
            store.put_with_key(Uint8Array::from(delta.as_bytes()).as_ref(), &key.to_js())
        {
            tracing::warn!("Persistence: delta put failed for {key}: {e:?}");
            return outcome(None);
        }
        outcome(Some(txn))
    }

    /// Write the ledger's row for a document (fire-and-forget). A row lost
    /// here only counts the document less precisely after a reload.
    pub fn save_meta(&self, document_id: Id<Document>, meta: &Meta) {
        let key = IdbKey::document(document_id);
        if let Err(e) = self
            .db
            .transaction_with_str_and_mode(IdbStore::Meta.name(), IdbTransactionMode::Readwrite)
            .and_then(|txn| txn.object_store(IdbStore::Meta.name()))
            .and_then(|store| {
                store.put_with_key(
                    Uint8Array::from(meta.encode().as_slice()).as_ref(),
                    &key.to_js(),
                )
            })
        {
            tracing::warn!("Persistence: meta put failed for {key}: {e:?}");
        }
    }

    /// Load every ledger row, keyed by its document. Resolves to an empty
    /// list when the read failed; a row that does not decode is skipped.
    pub fn load_meta(&self) -> oneshot::Receiver<Vec<(Id<Document>, Meta)>> {
        let (tx, rx) = answer();
        let Ok(txn) = self.db.transaction_with_str(IdbStore::Meta.name()) else {
            tx.send(Vec::new());
            return rx;
        };
        let requests = txn
            .object_store(IdbStore::Meta.name())
            .and_then(|store| Ok((store.get_all_keys()?, store.get_all()?)));
        let Ok((keys, rows)) = requests else {
            tx.send(Vec::new());
            return rx;
        };
        // Both requests list the rows in key order, so the transaction's
        // `complete` pairs them.
        let tx_ok = tx.clone();
        let on_complete =
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
                let as_array = |r: &web_sys::IdbRequest| {
                    r.result()
                        .ok()
                        .and_then(|v| v.dyn_into::<js_sys::Array>().ok())
                };
                let (Some(keys), Some(rows)) = (as_array(&keys), as_array(&rows)) else {
                    tx_ok.send(Vec::new());
                    return;
                };
                let metas = keys
                    .iter()
                    .zip(rows.iter())
                    .filter_map(|(key, row)| {
                        let id = IdbKey::document_of(&key.as_string()?)?;
                        let row = row.dyn_into::<Uint8Array>().ok()?.to_vec();
                        Some((id, Meta::decode(&row)?))
                    })
                    .collect();
                tx_ok.send(metas);
            });
        txn.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
        on_complete.forget();
        let on_abort = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
            tx.send(Vec::new());
        });
        txn.set_onabort(Some(on_abort.as_ref().unchecked_ref()));
        on_abort.forget();
        rx
    }

    /// Keep `inviter` as the inviter an open of `user` proved for
    /// `document_id` (`SYNC-238`, `SYNC-244`, fire-and-forget). A row already
    /// there stays: the add fails on it, and no later pin replaces the kept
    /// one (`SYNC-239`).
    pub fn save_inviter(
        &self,
        user: Id<User>,
        document_id: Id<Document>,
        inviter: &FixedBytes<ambre_core::InviterPin>,
    ) {
        let key = IdbKey::inviter(user, document_id);
        if let Err(e) = self
            .db
            .transaction_with_str_and_mode(
                IdbStore::TrustedKeys.name(),
                IdbTransactionMode::Readwrite,
            )
            .and_then(|txn| txn.object_store(IdbStore::TrustedKeys.name()))
            .and_then(|store| {
                store.add_with_key(Uint8Array::from(inviter.as_slice()).as_ref(), &key.to_js())
            })
        {
            tracing::warn!("Persistence: inviter add failed for {key}: {e:?}");
        }
    }

    /// Keep `document_id` as the settings document of `user` on this device
    /// (`SETTINGS-031`, fire-and-forget). A row there stays: the add fails
    /// on it, so no later answer replaces the kept one.
    pub fn save_settings_document(&self, user: Id<User>, document_id: Id<Document>) {
        let key = IdbKey::settings(user);
        let row = JsValue::from_str(&IdbKey::document(document_id).0);
        if let Err(e) = self
            .db
            .transaction_with_str_and_mode(
                IdbStore::TrustedKeys.name(),
                IdbTransactionMode::Readwrite,
            )
            .and_then(|txn| txn.object_store(IdbStore::TrustedKeys.name()))
            .and_then(|store| store.add_with_key(&row, &key.to_js()))
        {
            tracing::warn!("Persistence: settings add failed for {key}: {e:?}");
        }
    }

    /// The settings document `user` kept on this device, or `None` when the
    /// store holds none or the read failed (`SETTINGS-031`).
    pub fn load_settings_document(
        &self,
        user: Id<User>,
    ) -> oneshot::Receiver<Option<Id<Document>>> {
        let (tx, rx) = answer();
        let key = IdbKey::settings(user);
        let request = self
            .db
            .transaction_with_str(IdbStore::TrustedKeys.name())
            .and_then(|txn| txn.object_store(IdbStore::TrustedKeys.name()))
            .and_then(|store| store.get(&key.to_js()));
        let Ok(request) = request else {
            tx.send(None);
            return rx;
        };
        let tx_ok = tx.clone();
        let req = request.clone();
        let on_success = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
            let kept = req
                .result()
                .ok()
                .and_then(|value| value.as_string())
                .and_then(|text| IdbKey::document_of(&text));
            tx_ok.send(kept);
        });
        request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
        on_success.forget();
        let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
            tx.send(None);
        });
        request.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_error.forget();
        rx
    }

    /// Keep `kept`, where the log of `document_id` stood for `user`
    /// (`SYNC-290`, fire-and-forget). A later head replaces the row.
    pub fn save_kept_log(
        &self,
        user: Id<User>,
        document_id: Id<Document>,
        kept: &ambre_bus::KeptLog,
    ) {
        let key = IdbKey::kept_log(user, document_id);
        let Ok(row) = kept.to_row() else {
            tracing::warn!("Persistence: kept log of {key} does not encode");
            return;
        };
        if let Err(e) = self
            .db
            .transaction_with_str_and_mode(
                IdbStore::TrustedKeys.name(),
                IdbTransactionMode::Readwrite,
            )
            .and_then(|txn| txn.object_store(IdbStore::TrustedKeys.name()))
            .and_then(|store| {
                store.put_with_key(Uint8Array::from(row.as_bytes()).as_ref(), &key.to_js())
            })
        {
            tracing::warn!("Persistence: kept log put failed for {key}: {e:?}");
        }
    }

    /// Load every log `user` kept, keyed by its document (`SYNC-290`).
    /// Another user's row is never read. Resolves to an empty list when the
    /// read failed; a row that is no kept log is skipped.
    pub fn load_kept_logs(
        &self,
        user: Id<User>,
    ) -> oneshot::Receiver<Vec<(Id<Document>, ambre_bus::KeptLog)>> {
        let (tx, rx) = answer();
        let Ok(txn) = self.db.transaction_with_str(IdbStore::TrustedKeys.name()) else {
            tx.send(Vec::new());
            return rx;
        };
        let requests = IdbKey::kept_logs(user).and_then(|range| {
            let store = txn.object_store(IdbStore::TrustedKeys.name())?;
            Ok((
                store.get_all_keys_with_key(&range)?,
                store.get_all_with_key(&range)?,
            ))
        });
        let Ok((keys, rows)) = requests else {
            tx.send(Vec::new());
            return rx;
        };
        let tx_ok = tx.clone();
        let on_complete =
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
                let as_array = |r: &web_sys::IdbRequest| {
                    r.result()
                        .ok()
                        .and_then(|v| v.dyn_into::<js_sys::Array>().ok())
                };
                let (Some(keys), Some(rows)) = (as_array(&keys), as_array(&rows)) else {
                    tx_ok.send(Vec::new());
                    return;
                };
                let kept = keys
                    .iter()
                    .zip(rows.iter())
                    .filter_map(|(key, row)| {
                        let id = IdbKey::kept_log_of(user, &key)?;
                        let row = row.dyn_into::<Uint8Array>().ok()?.to_vec();
                        let row = ambre_core::Payload::<ambre_bus::KeptLogRow>::new(row);
                        Some((id, ambre_bus::KeptLog::from_row(&row)?))
                    })
                    .collect();
                tx_ok.send(kept);
            });
        txn.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
        on_complete.forget();
        let on_abort = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
            tx.send(Vec::new());
        });
        txn.set_onabort(Some(on_abort.as_ref().unchecked_ref()));
        on_abort.forget();
        rx
    }

    /// Load every inviter `user` kept, keyed by its document (`SYNC-238`).
    /// Another user's row is never read (`SYNC-244`). Resolves to an empty
    /// list when the read failed; a row that is not a pin is skipped.
    pub fn load_inviters(
        &self,
        user: Id<User>,
    ) -> oneshot::Receiver<Vec<(Id<Document>, FixedBytes<ambre_core::InviterPin>)>> {
        let (tx, rx) = answer();
        let Ok(txn) = self.db.transaction_with_str(IdbStore::TrustedKeys.name()) else {
            tx.send(Vec::new());
            return rx;
        };
        let requests = IdbKey::inviters(user).and_then(|range| {
            let store = txn.object_store(IdbStore::TrustedKeys.name())?;
            Ok((
                store.get_all_keys_with_key(&range)?,
                store.get_all_with_key(&range)?,
            ))
        });
        let Ok((keys, rows)) = requests else {
            tx.send(Vec::new());
            return rx;
        };
        // Both requests list the rows in key order, so the transaction's
        // `complete` pairs them.
        let tx_ok = tx.clone();
        let on_complete =
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
                let as_array = |r: &web_sys::IdbRequest| {
                    r.result()
                        .ok()
                        .and_then(|v| v.dyn_into::<js_sys::Array>().ok())
                };
                let (Some(keys), Some(rows)) = (as_array(&keys), as_array(&rows)) else {
                    tx_ok.send(Vec::new());
                    return;
                };
                let inviters = keys
                    .iter()
                    .zip(rows.iter())
                    .filter_map(|(key, row)| {
                        let id = IdbKey::inviter_of(user, &key)?;
                        let row = row.dyn_into::<Uint8Array>().ok()?.to_vec();
                        Some((id, FixedBytes::from_slice(&row).ok()?))
                    })
                    .collect();
                tx_ok.send(inviters);
            });
        txn.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
        on_complete.forget();
        let on_abort = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
            tx.send(Vec::new());
        });
        txn.set_onabort(Some(on_abort.as_ref().unchecked_ref()));
        on_abort.forget();
        rx
    }

    /// Ask the browser to keep the store through storage pressure
    /// (`RESID-020`). The browser may refuse; the store works either way.
    pub fn request_persistent() {
        let Some(storage) = web_sys::window().map(|w| w.navigator().storage()) else {
            return;
        };
        match storage.persist() {
            Ok(promise) => {
                wasm_bindgen_futures::spawn_local(async move {
                    let granted = wasm_bindgen_futures::JsFuture::from(promise)
                        .await
                        .ok()
                        .and_then(|v| v.as_bool());
                    tracing::info!("Persistence: persistent storage granted: {granted:?}");
                });
            }
            Err(e) => tracing::warn!("Persistence: persist() failed: {e:?}"),
        }
    }

    /// Put `snapshot` and drop the document's deltas, in one transaction.
    /// `None` when the transaction could not be opened or written to.
    fn write_snapshot(
        &self,
        document_id: Id<Document>,
        snapshot: &Payload<SealedRowBytes>,
    ) -> Option<web_sys::IdbTransaction> {
        let key = IdbKey::document(document_id);
        let stores = js_sys::Array::of2(
            &JsValue::from_str(IdbStore::Snapshots.name()),
            &JsValue::from_str(IdbStore::Deltas.name()),
        );
        let txn = match self
            .db
            .transaction_with_str_sequence_and_mode(&stores, IdbTransactionMode::Readwrite)
        {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!("Persistence: save txn failed for {key}: {e:?}");
                return None;
            }
        };
        let (Ok(snapshots), Ok(deltas)) = (
            txn.object_store(IdbStore::Snapshots.name()),
            txn.object_store(IdbStore::Deltas.name()),
        ) else {
            tracing::warn!("Persistence: save object_store failed for {key}");
            return None;
        };
        if let Err(e) =
            snapshots.put_with_key(Uint8Array::from(snapshot.as_bytes()).as_ref(), &key.to_js())
        {
            tracing::warn!("Persistence: save put failed for {key}: {e:?}");
            return None;
        }
        match rows_of(document_id) {
            Some(range) => {
                if let Err(e) = deltas.delete(&range) {
                    tracing::warn!("Persistence: delta sweep failed for {key}: {e:?}");
                }
            }
            None => tracing::warn!("Persistence: no delta range for {key}"),
        }
        Some(txn)
    }

    /// Save a snapshot and report when the write is **durable**.
    ///
    /// [`save_snapshot`](Self::save_snapshot) is fire-and-forget, which is right
    /// for the per-edit persist. The page stays open and the transaction commits
    /// on the next turn of the event loop. It is wrong for a caller that is about
    /// to navigate away. Opening an `.ambre` file whose document is of another
    /// kind hard-reloads the page (`route::needs_reload`). A transaction still
    /// open when the document unloads is aborted, taking the file with it.
    ///
    /// So this one resolves on the transaction's `complete`, not on the request's
    /// `success`. The former is the commit; the latter only says the write was
    /// accepted into it. [`Commit::Lost`] on any failure, so a caller can tell
    /// the user the file did not land instead of navigating to an empty
    /// document.
    pub fn save_snapshot_committed(
        &self,
        document_id: Id<Document>,
        snapshot: Payload<SealedRowBytes>,
    ) -> oneshot::Receiver<Commit> {
        let (tx, rx) = answer();
        let Some(txn) = self.write_snapshot(document_id, &snapshot) else {
            tx.send(Commit::Lost);
            return rx;
        };

        let tx_done = tx.clone();
        let on_complete = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {
            tx_done.send(Commit::Landed);
        });
        txn.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
        on_complete.forget();

        // `error` and `abort` are distinct events on a transaction and either one
        // means the bytes are not there; both answer the same way.
        let tx_err = tx.clone();
        let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {
            tx_err.send(Commit::Lost);
        });
        txn.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_error.forget();
        let on_abort = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {
            tx.send(Commit::Lost);
        });
        txn.set_onabort(Some(on_abort.as_ref().unchecked_ref()));
        on_abort.forget();

        rx
    }

    /// Load a document's most recent snapshot.
    ///
    /// Returns a one-shot receiver resolving to `Some(bytes)` if a snapshot
    /// exists, or `None` (no snapshot / read error). Awaited on the Main thread.
    pub fn load_snapshot(
        &self,
        document_id: Id<Document>,
    ) -> oneshot::Receiver<Option<Payload<SealedRowBytes>>> {
        let (tx, rx) = answer();
        let key = IdbKey::document(document_id);

        let txn = match self.db.transaction_with_str(IdbStore::Snapshots.name()) {
            Ok(t) => t,
            Err(_) => {
                tx.send(None);
                return rx;
            }
        };
        let store = match txn.object_store(IdbStore::Snapshots.name()) {
            Ok(s) => s,
            Err(_) => {
                tx.send(None);
                return rx;
            }
        };
        let request = match store.get(&key.to_js()) {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!("Persistence: load get failed for {key}: {e:?}");
                tx.send(None);
                return rx;
            }
        };

        let tx_ok = tx.clone();
        let req = request.clone();
        let on_success =
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
                let data = req
                    .result()
                    .ok()
                    .filter(|v| !v.is_undefined() && !v.is_null())
                    .and_then(|v| v.dyn_into::<Uint8Array>().ok())
                    .map(|a| Payload::<SealedRowBytes>::new(a.to_vec()));
                tx_ok.send(data);
            });
        request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
        on_success.forget();

        let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
            tx.send(None);
        });
        request.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_error.forget();

        rx
    }

    /// Load every delta written since a document's snapshot, in no set order.
    ///
    /// Resolves to an empty list when there is none or the read failed.
    pub fn load_deltas(
        &self,
        document_id: Id<Document>,
    ) -> oneshot::Receiver<Vec<Payload<SealedRowBytes>>> {
        let (tx, rx) = answer();
        let request = self
            .db
            .transaction_with_str(IdbStore::Deltas.name())
            .and_then(|txn| txn.object_store(IdbStore::Deltas.name()))
            .ok()
            .zip(rows_of(document_id))
            .and_then(|(store, range)| store.get_all_with_key(&range).ok());
        let Some(request) = request else {
            tx.send(Vec::new());
            return rx;
        };

        let tx_ok = tx.clone();
        let req = request.clone();
        let on_success =
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
                let deltas = req
                    .result()
                    .ok()
                    .and_then(|v| v.dyn_into::<js_sys::Array>().ok())
                    .map(|rows| {
                        rows.iter()
                            .filter_map(|row| row.dyn_into::<Uint8Array>().ok())
                            .map(|a| Payload::<SealedRowBytes>::new(a.to_vec()))
                            .collect()
                    })
                    .unwrap_or_default();
                tx_ok.send(deltas);
            });
        request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
        on_success.forget();

        let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
            tx.send(Vec::new());
        });
        request.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_error.forget();

        rx
    }

    /// Record one session of this user on a document (fire-and-forget).
    ///
    /// Written at the session identity, before any of its operations
    /// (`AUTHOR-028`). A lost row only loses that session's unsent tail.
    pub fn save_session(
        &self,
        document_id: Id<Document>,
        peer: ambre_core::PeerId,
        nonce: FixedBytes<SessionNonce>,
    ) {
        let key = IdbKey::session(document_id, peer);
        let Some(store) = self.sessions_store(&key) else {
            return;
        };
        let mut value = [0u8; 24];
        let (head, tail) = value.split_at_mut(8);
        head.copy_from_slice(&peer.get().to_le_bytes());
        tail.copy_from_slice(nonce.as_slice());
        if let Err(e) =
            store.put_with_key(Uint8Array::from(value.as_slice()).as_ref(), &key.to_js())
        {
            tracing::warn!("Persistence: session put failed for {key}: {e:?}");
        }
    }

    /// Drop one session the relay already holds whole (fire-and-forget).
    pub fn forget_session(&self, document_id: Id<Document>, peer: ambre_core::PeerId) {
        let key = IdbKey::session(document_id, peer);
        let Some(store) = self.sessions_store(&key) else {
            return;
        };
        if let Err(e) = store.delete(&key.to_js()) {
            tracing::warn!("Persistence: session delete failed for {key}: {e:?}");
        }
    }

    /// The `sessions` store in a fresh read-write transaction, to write the
    /// row `key`.
    fn sessions_store(&self, key: &IdbKey) -> Option<web_sys::IdbObjectStore> {
        match self
            .db
            .transaction_with_str_and_mode(IdbStore::Sessions.name(), IdbTransactionMode::Readwrite)
            .and_then(|txn| txn.object_store(IdbStore::Sessions.name()))
        {
            Ok(store) => Some(store),
            Err(e) => {
                tracing::warn!("Persistence: session txn failed for {key}: {e:?}");
                None
            }
        }
    }

    /// Load every recorded session of this user on a document.
    ///
    /// Resolves to an empty list when there is none or the read failed. A row
    /// of the wrong length is skipped.
    pub fn load_sessions(
        &self,
        document_id: Id<Document>,
    ) -> oneshot::Receiver<Vec<(ambre_core::PeerId, FixedBytes<SessionNonce>)>> {
        let (tx, rx) = answer();
        let request = self
            .db
            .transaction_with_str(IdbStore::Sessions.name())
            .and_then(|txn| txn.object_store(IdbStore::Sessions.name()))
            .ok()
            .zip(rows_of(document_id))
            .and_then(|(store, range)| store.get_all_with_key(&range).ok());
        let Some(request) = request else {
            tx.send(Vec::new());
            return rx;
        };

        let tx_ok = tx.clone();
        let req = request.clone();
        let on_success =
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
                let sessions = req
                    .result()
                    .ok()
                    .and_then(|v| v.dyn_into::<js_sys::Array>().ok())
                    .map(|rows| {
                        rows.iter()
                            .filter_map(|row| row.dyn_into::<Uint8Array>().ok())
                            .filter_map(|a| session_of(&a.to_vec()))
                            .collect()
                    })
                    .unwrap_or_default();
                tx_ok.send(sessions);
            });
        request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
        on_success.forget();

        let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
            tx.send(Vec::new());
        });
        request.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_error.forget();

        rx
    }

    /// Load the pinned TOFU keys for `user_id`, if any.
    ///
    /// Returns a one-shot receiver resolving to `Some(keys)` when this user's
    /// keys have been confirmed before, or `None` (first invitation / read
    /// error). The Main thread awaits it and compares against the freshly
    /// fetched keys to classify the trust state
    /// (`ambre-spec-key-verification.md`).
    pub fn load_trusted_key(
        &self,
        user_id: Id<User>,
    ) -> oneshot::Receiver<Option<ambre_bus::RecipientKeys>> {
        let (tx, rx) = answer();
        let key = IdbKey::user(user_id);

        let txn = match self.db.transaction_with_str(IdbStore::TrustedKeys.name()) {
            Ok(t) => t,
            Err(_) => {
                tx.send(None);
                return rx;
            }
        };
        let store = match txn.object_store(IdbStore::TrustedKeys.name()) {
            Ok(s) => s,
            Err(_) => {
                tx.send(None);
                return rx;
            }
        };
        let request = match store.get(&key.to_js()) {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!("Persistence: trusted_key get failed for {key}: {e:?}");
                tx.send(None);
                return rx;
            }
        };

        let tx_ok = tx.clone();
        let req = request.clone();
        let on_success =
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
                // Only the two keys, 64 bytes, are a valid pin. Anything else
                // is treated as absent, so the caller re-confirms rather than
                // trusting a truncated row. A pin of the exchange key alone,
                // 32 bytes, asks again too: its signing key was never shown
                // (`CHROME-141`).
                let data = req
                    .result()
                    .ok()
                    .filter(|v| !v.is_undefined() && !v.is_null())
                    .and_then(|v| v.dyn_into::<Uint8Array>().ok())
                    .map(|a| a.to_vec())
                    .and_then(|v| pinned_keys(&v));
                tx_ok.send(data);
            });
        request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
        on_success.forget();

        let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
            tx.send(None);
        });
        request.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        on_error.forget();

        rx
    }

    /// Pin `keys` as the trusted TOFU keys for `user_id` (fire-and-forget):
    /// the exchange key, then the signing key, 64 bytes in one row.
    ///
    /// Called on the user's confirmation in the share dialog, and again when they
    /// deliberately re-pin after a "key changed" alert. The transaction
    /// auto-commits when the Main thread returns to its event loop.
    pub fn save_trusted_key(&self, user_id: Id<User>, keys: &ambre_bus::RecipientKeys) {
        let row = IdbKey::user(user_id);
        let txn = match self.db.transaction_with_str_and_mode(
            IdbStore::TrustedKeys.name(),
            IdbTransactionMode::Readwrite,
        ) {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!("Persistence: trusted_key save txn failed for {row}: {e:?}");
                return;
            }
        };
        let store = match txn.object_store(IdbStore::TrustedKeys.name()) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("Persistence: trusted_key object_store failed for {row}: {e:?}");
                return;
            }
        };

        let pin = [keys.exchange.as_slice(), keys.signing.as_slice()].concat();
        let array = Uint8Array::from(pin.as_slice());
        if let Err(e) = store.put_with_key(array.as_ref(), &row.to_js()) {
            tracing::warn!("Persistence: trusted_key put failed for {row}: {e:?}");
        }
    }

    /// Remove a document's snapshot, its deltas, its sessions and its ledger
    /// row: the copy leaves the store, and a reopen fetches it (`RESID-012`).
    pub fn delete_snapshot(&self, document_id: Id<Document>) {
        let key = IdbKey::document(document_id);
        let stores = js_sys::Array::of4(
            &JsValue::from_str(IdbStore::Snapshots.name()),
            &JsValue::from_str(IdbStore::Deltas.name()),
            &JsValue::from_str(IdbStore::Sessions.name()),
            &JsValue::from_str(IdbStore::Meta.name()),
        );
        let Ok(txn) = self
            .db
            .transaction_with_str_sequence_and_mode(&stores, IdbTransactionMode::Readwrite)
        else {
            return;
        };
        for name in [IdbStore::Snapshots, IdbStore::Meta].map(IdbStore::name) {
            if let Ok(store) = txn.object_store(name)
                && let Err(e) = store.delete(&key.to_js())
            {
                tracing::warn!("Persistence: {name} delete failed for {key}: {e:?}");
            }
        }
        for name in [IdbStore::Deltas, IdbStore::Sessions].map(IdbStore::name) {
            if let (Ok(store), Some(range)) = (txn.object_store(name), rows_of(document_id))
                && let Err(e) = store.delete(&range)
            {
                tracing::warn!("Persistence: {name} delete failed for {key}: {e:?}");
            }
        }
    }

    /// Keep a draft's sealed `row` under `key`, in place of the row there
    /// (fire-and-forget). A lost write leaves the draft as it was at the
    /// write before.
    pub fn save_draft(&self, key: &DraftKey, row: &Payload<SealedRowBytes>) {
        if let Some(store) = self.drafts_store()
            && let Err(e) = store.put_with_key(
                &Uint8Array::from(row.as_bytes()),
                &JsValue::from_str(key.as_str()),
            )
        {
            tracing::warn!("Persistence: draft put failed: {e:?}");
        }
    }

    /// Delete the draft under `key` (fire-and-forget).
    pub fn delete_draft(&self, key: &DraftKey) {
        if let Some(store) = self.drafts_store()
            && let Err(e) = store.delete(&JsValue::from_str(key.as_str()))
        {
            tracing::warn!("Persistence: draft delete failed: {e:?}");
        }
    }

    /// Delete every draft whose key falls in `lower..=upper`
    /// (fire-and-forget).
    pub fn delete_drafts(&self, lower: &DraftKey, upper: &DraftKey) {
        let range = web_sys::IdbKeyRange::bound(
            &JsValue::from_str(lower.as_str()),
            &JsValue::from_str(upper.as_str()),
        );
        if let (Some(store), Ok(range)) = (self.drafts_store(), range)
            && let Err(e) = store.delete(&range)
        {
            tracing::warn!("Persistence: drafts delete failed: {e:?}");
        }
    }

    /// Delete every draft on the device (fire-and-forget).
    pub fn clear_drafts(&self) {
        if let Some(store) = self.drafts_store()
            && let Err(e) = store.clear()
        {
            tracing::warn!("Persistence: drafts clear failed: {e:?}");
        }
    }

    /// The `drafts` store in a fresh read-write transaction.
    fn drafts_store(&self) -> Option<web_sys::IdbObjectStore> {
        match self
            .db
            .transaction_with_str_and_mode(IdbStore::Drafts.name(), IdbTransactionMode::Readwrite)
            .and_then(|txn| txn.object_store(IdbStore::Drafts.name()))
        {
            Ok(store) => Some(store),
            Err(e) => {
                tracing::warn!("Persistence: drafts txn failed: {e:?}");
                None
            }
        }
    }

    /// Load every draft whose key falls in `lower..=upper`, as its key and
    /// its row. Resolves to an empty list when the read failed. A row kept as
    /// text before the store was sealed comes back as its bytes. It then fails
    /// to open like any row that is not sealed.
    pub fn load_drafts(
        &self,
        lower: &DraftKey,
        upper: &DraftKey,
    ) -> oneshot::Receiver<Vec<(DraftKey, Payload<SealedRowBytes>)>> {
        let (tx, rx) = answer();
        let range = web_sys::IdbKeyRange::bound(
            &JsValue::from_str(lower.as_str()),
            &JsValue::from_str(upper.as_str()),
        );
        let Ok(txn) = self.db.transaction_with_str(IdbStore::Drafts.name()) else {
            tx.send(Vec::new());
            return rx;
        };
        let requests = txn.object_store(IdbStore::Drafts.name()).and_then(|store| {
            let range = range?;
            Ok((
                store.get_all_keys_with_key(&range)?,
                store.get_all_with_key(&range)?,
            ))
        });
        let Ok((keys, rows)) = requests else {
            tx.send(Vec::new());
            return rx;
        };
        // Both requests list the rows in key order, so the transaction's
        // `complete` pairs them.
        let tx_ok = tx.clone();
        let on_complete =
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
                let as_array = |r: &web_sys::IdbRequest| {
                    r.result()
                        .ok()
                        .and_then(|v| v.dyn_into::<js_sys::Array>().ok())
                };
                let (Some(keys), Some(rows)) = (as_array(&keys), as_array(&rows)) else {
                    tx_ok.send(Vec::new());
                    return;
                };
                let drafts = keys
                    .iter()
                    .zip(rows.iter())
                    .filter_map(|(key, row)| {
                        let row = match row.as_string() {
                            Some(text) => text.into_bytes(),
                            None => row.dyn_into::<Uint8Array>().ok()?.to_vec(),
                        };
                        Some((
                            DraftKey::new(key.as_string()?),
                            Payload::<SealedRowBytes>::new(row),
                        ))
                    })
                    .collect();
                tx_ok.send(drafts);
            });
        txn.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
        on_complete.forget();
        let on_abort = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
            tx.send(Vec::new());
        });
        txn.set_onabort(Some(on_abort.as_ref().unchecked_ref()));
        on_abort.forget();
        rx
    }
}

/// How a write transaction ends: `complete`, or an `abort` that names the
/// quota or anything else. `None` is a write that never reached the store.
///
/// An `error` on a request aborts its transaction, so `abort` alone answers.
fn outcome(txn: Option<web_sys::IdbTransaction>) -> oneshot::Receiver<Stored> {
    let (tx, rx) = answer();
    let Some(txn) = txn else {
        tx.send(Stored::Failed);
        return rx;
    };
    let tx_done = tx.clone();
    let on_complete = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {
        tx_done.send(Stored::Done);
    });
    txn.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
    on_complete.forget();
    let aborted = txn.clone();
    let on_abort = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {
        let name = aborted.error().map(|e| e.name());
        if name.as_deref() == Some("QuotaExceededError") {
            tx.send(Stored::Quota);
        } else {
            tracing::warn!("Persistence: a write aborted ({name:?})");
            tx.send(Stored::Failed);
        }
    });
    txn.set_onabort(Some(on_abort.as_ref().unchecked_ref()));
    on_abort.forget();
    rx
}

/// The key range holding every row of `document`, in a store whose keys open
/// with [`IdbKey::document`] and a colon. It runs from `"{key}:"` up to
/// `"{key};"`, the character after the colon.
fn rows_of(document: Id<Document>) -> Option<web_sys::IdbKeyRange> {
    let key = IdbKey::document(document);
    web_sys::IdbKeyRange::bound(
        &JsValue::from_str(&format!("{key}:")),
        &JsValue::from_str(&format!("{key};")),
    )
    .ok()
}

/// Extract the `IdbDatabase` from an IndexedDB open-request event target.
fn request_database(event: &web_sys::Event) -> Option<IdbDatabase> {
    event
        .target()
        .and_then(|t| t.dyn_into::<IdbOpenDbRequest>().ok())
        .and_then(|req| req.result().ok())
        .and_then(|r| r.dyn_into::<IdbDatabase>().ok())
}

// ============================================================================
// wasm tests (headless Chrome, `just test-wasm`). Exercise the two paths the
// TOFU store adds (`ambre-spec-key-verification.md`, CHROME-053) that a native
// test cannot reach. One is the trusted_keys roundtrip. The other is the
// upgrade to the next version, which must add trusted_keys WITHOUT a
// ConstraintError on the existing snapshots store.
// ============================================================================
/// The unit tests of this module.
#[cfg(test)]
#[path = "persistence_wasm_tests.rs"]
mod wasm_tests;
