//! The IndexedDB store of the Logic thread: its row keys, its handle and every
//! request it sends.

use js_sys::Uint8Array;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{IdbDatabase, IdbOpenDbRequest, IdbTransactionMode};

use ambre_bus::{DraftKey, RecordRow};
use ambre_core::{FixedBytes, Payload, RowTag, SealedRowBytes, Version};
use futures_channel::oneshot;

use super::*;

// layout-exception: the browser-storage rule admits this one file of the crate
// (`UI-THREAD-004`). Each method left here reaches IndexedDB, so none can move.

/// The name of a database the store opens: a user's, or one a test opens
/// apart. It lives beside the one call that opens it, so its field stays
/// private to this module and to the schema below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DbName<'a>(&'a str);

/// The one database every user shared before each user had one. Its rows
/// keyed by identifier are dropped, never read (`RESID-039`).
pub(super) const SHARED_DB: DbName<'static> = DbName("ambre-persistence");

/// The key of one row, as IndexedDB holds it: text. Each constructor names
/// what the row belongs to by its tag, never by its identifier
/// (`RESID-036`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct IdbKey(String);

impl IdbKey {
    /// The row of the document or the record tagged `tag`: its 32 lowercase
    /// hex digits.
    pub(super) fn tagged(tag: &FixedBytes<RowTag>) -> Self {
        Self(tag.to_hex())
    }

    /// The prefix of a record's key in its store. A ledger row sits alone
    /// in its store, keyed by its tag. Each other record starts with a word
    /// and a colon, which no 32 hex digits start with.
    const fn prefix(row: RecordRow) -> &'static str {
        match row {
            RecordRow::Ledger => "",
            RecordRow::Inviter => "inviter:",
            RecordRow::KeptLog => "log:",
            RecordRow::Pin => "pin:",
            RecordRow::Settings => "settings:",
            // A session row is keyed by its document, then its own tag, as
            // [`IdbKey::session`] writes it: no record of this kind is kept.
            RecordRow::Session => "session:",
        }
    }

    /// The key of the record `row` under `tag`.
    pub(super) fn record(row: RecordRow, tag: &FixedBytes<RowTag>) -> Self {
        Self(format!("{}{}", Self::prefix(row), tag.to_hex()))
    }

    /// Every key [`IdbKey::record`] writes for `row`, and no other: from the
    /// prefix up to the character after its colon. A ledger row takes its
    /// whole store.
    fn records(row: RecordRow) -> Option<web_sys::IdbKeyRange> {
        let prefix = Self::prefix(row).strip_suffix(':')?;
        web_sys::IdbKeyRange::bound(
            &JsValue::from_str(&format!("{prefix}:")),
            &JsValue::from_str(&format!("{prefix};")),
        )
        .ok()
    }

    /// The tag a record key of `row` holds, as [`IdbKey::record`] wrote it.
    /// `None` for any other key.
    fn tag_of(row: RecordRow, key: &JsValue) -> Option<FixedBytes<RowTag>> {
        let text = key.as_string()?;
        FixedBytes::from_hex(text.strip_prefix(Self::prefix(row))?).ok()
    }

    /// A key no other delta of the document holds. It is the document's
    /// tag, then the time and a counter for this page. A random draw last
    /// parts another tab writing in the same millisecond.
    fn fresh_delta(document: &FixedBytes<RowTag>) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let count = NEXT.fetch_add(1, Ordering::Relaxed);
        let now = js_sys::Date::now() as u64;
        let draw = (js_sys::Math::random() * f64::from(u32::MAX)) as u32;
        let document = Self::tagged(document);
        Self(format!("{document}:{now:015}:{count:010}:{draw:08x}"))
    }

    /// The row of one session of `peer` on the document tagged `document`.
    fn session(document: &FixedBytes<RowTag>, session: &FixedBytes<RowTag>) -> Self {
        Self(format!(
            "{}:{}",
            Self::tagged(document),
            Self::tagged(session)
        ))
    }

    /// The key, for the call into IndexedDB.
    pub(super) fn to_js(&self) -> JsValue {
        JsValue::from_str(&self.0)
    }
}

impl std::fmt::Display for IdbKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Which record a second write of one key keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// The first: a later write fails on the row there (`SYNC-239`).
    First,
    /// The latest: a later write replaces the row.
    Latest,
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

/// An open IndexedDB handle on the database of one user.
///
/// Created once per session via [`open`](PersistenceStore::open), once the
/// session names its user. The database and its object stores are created
/// on first visit. All operations are async.
#[derive(Clone)]
pub struct PersistenceStore {
    pub(super) db: IdbDatabase,
}

impl PersistenceStore {
    /// Open the database of the user tagged `user`, creating its object
    /// stores on first visit (`RESID-037`). The database every user shared
    /// before is deleted, unread (`RESID-039`).
    ///
    /// Returns a one-shot receiver resolving once to the store (or an error
    /// string). The caller awaits it on the Main thread.
    pub fn open(user: &FixedBytes<RowTag>) -> oneshot::Receiver<Result<Self, String>> {
        // The tag of the user follows the prefix, so the name names no
        // account (`RESID-037`).
        let name = format!("ambre-store-{}", user.to_hex());
        let opened = Self::open_named(DbName(&name));
        drop_database(SHARED_DB);
        opened
    }

    /// Erases the database of the user tagged `user`: every row in one
    /// transaction, then the database itself (`RESID-051`). Another tab that
    /// still holds it delays the delete, never the rows.
    pub async fn erase(user: &FixedBytes<RowTag>) {
        let name = format!("ambre-store-{}", user.to_hex());
        if let Ok(Ok(store)) = Self::open_named(DbName(&name)).await {
            let _ = store.clear().await;
            store.db.close();
        }
        drop_database(DbName(&name));
    }

    /// Deletes every row of every store. The answer comes once the
    /// transaction ended.
    fn clear(&self) -> oneshot::Receiver<()> {
        let (tx, rx) = answer();
        let names: js_sys::Array = IdbStore::ALL
            .iter()
            .map(|store| JsValue::from_str(store.name()))
            .collect();
        let Ok(txn) = self
            .db
            .transaction_with_str_sequence_and_mode(&names, IdbTransactionMode::Readwrite)
        else {
            tx.send(());
            return rx;
        };
        for store in IdbStore::ALL {
            if let Ok(store) = txn.object_store(store.name()) {
                let _ = store.clear();
            }
        }
        let ended = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| tx.send(()));
        txn.set_oncomplete(Some(ended.as_ref().unchecked_ref()));
        txn.set_onabort(Some(ended.as_ref().unchecked_ref()));
        ended.forget();
        rx
    }

    /// Open a named database at [`DB_VERSION`], running the shared upgrade path.
    /// [`open`](Self::open) names the user's database; tests pass a unique
    /// name so each runs against an isolated database.
    pub(super) fn open_named(db_name: DbName<'_>) -> oneshot::Receiver<Result<Self, String>> {
        Self::open_at(db_name, DB_VERSION)
    }

    /// Open a named database at a given version. Only a test passes a version
    /// other than [`DB_VERSION`], to run the upgrade a later version runs.
    pub(super) fn open_at(
        db_name: DbName<'_>,
        version: Version<IdbShape>,
    ) -> oneshot::Receiver<Result<Self, String>> {
        let (tx, rx) = answer();

        let Some(factory) = factory() else {
            tx.send(Err("IndexedDB unavailable".into()));
            return rx;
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

    /// Save a document's CRDT snapshot under the document's tag.
    ///
    /// The same transaction drops the document's deltas: the snapshot was
    /// exported after every one of them, so it holds them all. The
    /// transaction auto-commits when the Main thread returns to its event
    /// loop. The receiver says how it ended, so a quota refusal can be met
    /// (`RESID-017`).
    pub fn save_snapshot(
        &self,
        document: &FixedBytes<RowTag>,
        snapshot: &Payload<SealedRowBytes>,
    ) -> oneshot::Receiver<Stored> {
        outcome(self.write_snapshot(document, snapshot))
    }

    /// Append one delta to a document's log.
    ///
    /// The next [`save_snapshot`](Self::save_snapshot) folds it away. The
    /// receiver says how the write ended.
    pub fn save_delta(
        &self,
        document: &FixedBytes<RowTag>,
        delta: &Payload<SealedRowBytes>,
    ) -> oneshot::Receiver<Stored> {
        let key = IdbKey::fresh_delta(document);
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

    /// Write the sealed record `row` under `tag` (fire-and-forget). With
    /// [`Keep::First`] a row already there stays, and the add fails on it.
    /// A ledger row lost here only counts its document less precisely after
    /// a reload.
    pub fn put_record(
        &self,
        row: RecordRow,
        tag: &FixedBytes<RowTag>,
        sealed: &Payload<SealedRowBytes>,
        keep: Keep,
    ) {
        let key = IdbKey::record(row, tag);
        let name = record_store(row).name();
        let bytes = Uint8Array::from(sealed.as_bytes());
        if let Err(e) = self
            .db
            .transaction_with_str_and_mode(name, IdbTransactionMode::Readwrite)
            .and_then(|txn| txn.object_store(name))
            .and_then(|store| match keep {
                Keep::First => store.add_with_key(bytes.as_ref(), &key.to_js()),
                Keep::Latest => store.put_with_key(bytes.as_ref(), &key.to_js()),
            })
        {
            tracing::warn!("Persistence: {row:?} write failed: {e:?}");
        }
    }

    /// As [`put_record`](Self::put_record), answering once the transaction
    /// committed or failed. A pin lands before the invite it vouches for
    /// leaves (`CHROME-052`).
    pub fn put_record_committed(
        &self,
        row: RecordRow,
        tag: &FixedBytes<RowTag>,
        sealed: &Payload<SealedRowBytes>,
        keep: Keep,
    ) -> oneshot::Receiver<Commit> {
        self.put_committed(record_store(row), &IdbKey::record(row, tag), sealed, keep)
    }

    /// Write one sealed row under `key`, answering once the transaction
    /// committed or failed.
    fn put_committed(
        &self,
        store: IdbStore,
        key: &IdbKey,
        sealed: &Payload<SealedRowBytes>,
        keep: Keep,
    ) -> oneshot::Receiver<Commit> {
        let (tx, rx) = answer();
        let name = store.name();
        let bytes = Uint8Array::from(sealed.as_bytes());
        let txn = self
            .db
            .transaction_with_str_and_mode(name, IdbTransactionMode::Readwrite)
            .ok();
        let written = txn.as_ref().and_then(|txn| {
            txn.object_store(name)
                .and_then(|store| match keep {
                    Keep::First => store.add_with_key(bytes.as_ref(), &key.to_js()),
                    Keep::Latest => store.put_with_key(bytes.as_ref(), &key.to_js()),
                })
                .ok()
        });
        let (Some(txn), Some(_)) = (txn, written) else {
            tracing::warn!("Persistence: {key} write failed");
            tx.send(Commit::Lost);
            return rx;
        };
        let tx_done = tx.clone();
        let on_complete = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {
            tx_done.send(Commit::Landed);
        });
        txn.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
        on_complete.forget();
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

    /// Delete the record `row` under `tag` (fire-and-forget).
    pub fn delete_record(&self, row: RecordRow, tag: &FixedBytes<RowTag>) {
        let key = IdbKey::record(row, tag);
        let name = record_store(row).name();
        if let Err(e) = self
            .db
            .transaction_with_str_and_mode(name, IdbTransactionMode::Readwrite)
            .and_then(|txn| txn.object_store(name))
            .and_then(|store| store.delete(&key.to_js()))
        {
            tracing::warn!("Persistence: {row:?} delete failed: {e:?}");
        }
    }

    /// The sealed record `row` under `tag`, or `None` when the store holds
    /// none or the read failed.
    pub fn load_record(
        &self,
        row: RecordRow,
        tag: &FixedBytes<RowTag>,
    ) -> oneshot::Receiver<Option<Payload<SealedRowBytes>>> {
        let key = IdbKey::record(row, tag);
        let name = record_store(row).name();
        let request = self
            .db
            .transaction_with_str(name)
            .and_then(|txn| txn.object_store(name))
            .and_then(|store| store.get(&key.to_js()));
        get_one(request.ok())
    }

    /// Every sealed record of the kind `row`, each with the tag its key
    /// holds. Resolves to an empty list when the read failed; a key of
    /// another shape is skipped.
    pub fn load_records(
        &self,
        row: RecordRow,
    ) -> oneshot::Receiver<Vec<(FixedBytes<RowTag>, Payload<SealedRowBytes>)>> {
        let (tx, rx) = answer();
        let name = record_store(row).name();
        let Ok(txn) = self.db.transaction_with_str(name) else {
            tx.send(Vec::new());
            return rx;
        };
        let requests = txn.object_store(name).and_then(|store| {
            Ok(match IdbKey::records(row) {
                Some(range) => (
                    store.get_all_keys_with_key(&range)?,
                    store.get_all_with_key(&range)?,
                ),
                None => (store.get_all_keys()?, store.get_all()?),
            })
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
                let (Some(keys), Some(rows)) = (as_array(&keys), as_array(&rows)) else {
                    tx_ok.send(Vec::new());
                    return;
                };
                let records = keys
                    .iter()
                    .zip(rows.iter())
                    .filter_map(|(key, value)| {
                        let tag = IdbKey::tag_of(row, &key)?;
                        let value = value.dyn_into::<Uint8Array>().ok()?.to_vec();
                        Some((tag, Payload::<SealedRowBytes>::new(value)))
                    })
                    .collect();
                tx_ok.send(records);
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
        document: &FixedBytes<RowTag>,
        snapshot: &Payload<SealedRowBytes>,
    ) -> Option<web_sys::IdbTransaction> {
        let key = IdbKey::tagged(document);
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
        match rows_of(document) {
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
        document: &FixedBytes<RowTag>,
        snapshot: Payload<SealedRowBytes>,
    ) -> oneshot::Receiver<Commit> {
        let (tx, rx) = answer();
        let Some(txn) = self.write_snapshot(document, &snapshot) else {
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
        document: &FixedBytes<RowTag>,
    ) -> oneshot::Receiver<Option<Payload<SealedRowBytes>>> {
        let key = IdbKey::tagged(document);
        let request = self
            .db
            .transaction_with_str(IdbStore::Snapshots.name())
            .and_then(|txn| txn.object_store(IdbStore::Snapshots.name()))
            .and_then(|store| store.get(&key.to_js()));
        get_one(request.ok())
    }

    /// Load every delta written since a document's snapshot, in no set order.
    ///
    /// Resolves to an empty list when there is none or the read failed.
    pub fn load_deltas(
        &self,
        document: &FixedBytes<RowTag>,
    ) -> oneshot::Receiver<Vec<Payload<SealedRowBytes>>> {
        let (tx, rx) = answer();
        let request = self
            .db
            .transaction_with_str(IdbStore::Deltas.name())
            .and_then(|txn| txn.object_store(IdbStore::Deltas.name()))
            .ok()
            .zip(rows_of(document))
            .and_then(|(store, range)| store.get_all_with_key(&range).ok());
        let Some(request) = request else {
            tx.send(Vec::new());
            return rx;
        };

        let tx_ok = tx.clone();
        let req = request.clone();
        let on_success =
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
                let deltas = as_array(&req)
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
    /// (`AUTHOR-028`). Answers once the row is durable, or lost: the copy that
    /// holds those operations is written after it (`RESID-055`).
    pub fn save_session(
        &self,
        document: &FixedBytes<RowTag>,
        session: &FixedBytes<RowTag>,
        sealed: &Payload<SealedRowBytes>,
    ) -> oneshot::Receiver<Commit> {
        let key = IdbKey::session(document, session);
        self.put_committed(IdbStore::Sessions, &key, sealed, Keep::Latest)
    }

    /// Drop one session the relay already holds whole (fire-and-forget).
    pub fn forget_session(&self, document: &FixedBytes<RowTag>, session: &FixedBytes<RowTag>) {
        let key = IdbKey::session(document, session);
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
    /// Resolves to an empty list when there is none or the read failed. Each
    /// row comes back sealed, as it was written (`RESID-044`).
    pub fn load_sessions(
        &self,
        document: &FixedBytes<RowTag>,
    ) -> oneshot::Receiver<Vec<Payload<SealedRowBytes>>> {
        let (tx, rx) = answer();
        let request = self
            .db
            .transaction_with_str(IdbStore::Sessions.name())
            .and_then(|txn| txn.object_store(IdbStore::Sessions.name()))
            .ok()
            .zip(rows_of(document))
            .and_then(|(store, range)| store.get_all_with_key(&range).ok());
        let Some(request) = request else {
            tx.send(Vec::new());
            return rx;
        };

        let tx_ok = tx.clone();
        let req = request.clone();
        let on_success =
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
                let sessions = as_array(&req)
                    .map(|rows| {
                        rows.iter()
                            .filter_map(|row| row.dyn_into::<Uint8Array>().ok())
                            .map(|a| Payload::<SealedRowBytes>::new(a.to_vec()))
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

    /// Remove a document's snapshot, its deltas, its sessions and its ledger
    /// row: the copy leaves the store, and a reopen fetches it (`RESID-012`).
    pub fn delete_snapshot(&self, document: &FixedBytes<RowTag>) {
        let key = IdbKey::tagged(document);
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
        // A ledger row is keyed by the document's tag alone, as a snapshot is.
        for name in [IdbStore::Snapshots, IdbStore::Meta].map(IdbStore::name) {
            if let Ok(store) = txn.object_store(name)
                && let Err(e) = store.delete(&key.to_js())
            {
                tracing::warn!("Persistence: {name} delete failed for {key}: {e:?}");
            }
        }
        for name in [IdbStore::Deltas, IdbStore::Sessions].map(IdbStore::name) {
            if let (Ok(store), Some(range)) = (txn.object_store(name), rows_of(document))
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

/// The key range holding every row of the document tagged `document`, in a
/// store whose keys open with its tag and a colon. It runs from `"{tag}:"`
/// up to `"{tag};"`, the character after the colon.
fn rows_of(document: &FixedBytes<RowTag>) -> Option<web_sys::IdbKeyRange> {
    let key = IdbKey::tagged(document);
    web_sys::IdbKeyRange::bound(
        &JsValue::from_str(&format!("{key}:")),
        &JsValue::from_str(&format!("{key};")),
    )
    .ok()
}

/// The store a record of `row` sits in: the ledger rows in their own, every
/// other record beside the pins.
const fn record_store(row: RecordRow) -> IdbStore {
    match row {
        RecordRow::Ledger => IdbStore::Meta,
        RecordRow::Inviter | RecordRow::KeptLog | RecordRow::Pin | RecordRow::Settings => {
            IdbStore::TrustedKeys
        }
        RecordRow::Session => IdbStore::Sessions,
    }
}

/// The `IdbFactory` of this origin, `None` where the browser has none.
fn factory() -> Option<web_sys::IdbFactory> {
    web_sys::window().and_then(|w| w.indexed_db().ok().flatten())
}

/// Delete the database `name` (fire-and-forget). The browser runs the
/// delete before any later open of the same name, and once every tab that
/// holds it open closed it.
pub(super) fn drop_database(name: DbName<'_>) {
    match factory().map(|factory| factory.delete_database(name.0)) {
        Some(Ok(_)) => {}
        Some(Err(e)) => tracing::warn!("Persistence: delete of {} failed: {e:?}", name.0),
        None => tracing::warn!("Persistence: no IndexedDB deletes {}", name.0),
    }
}

/// The list a finished request holds, `None` for any other result.
fn as_array(request: &web_sys::IdbRequest) -> Option<js_sys::Array> {
    request
        .result()
        .ok()
        .and_then(|v| v.dyn_into::<js_sys::Array>().ok())
}

/// The bytes one `get` finds, or `None` for no row, a failed read or no
/// request at all.
fn get_one(
    request: Option<web_sys::IdbRequest>,
) -> oneshot::Receiver<Option<Payload<SealedRowBytes>>> {
    let (tx, rx) = answer();
    let Some(request) = request else {
        tx.send(None);
        return rx;
    };
    let tx_ok = tx.clone();
    let req = request.clone();
    let on_success = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event: web_sys::Event| {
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

/// Extract the `IdbDatabase` from an IndexedDB open-request event target.
pub(super) fn request_database(event: &web_sys::Event) -> Option<IdbDatabase> {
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

/// The unit tests of the store, run in a browser.
#[cfg(test)]
#[path = "store_wasm_tests.rs"]
mod wasm_tests;
