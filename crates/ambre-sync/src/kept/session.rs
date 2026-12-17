use super::*;

/// The form of a kept record. A record of another form opens nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum KeptForm {
    /// The first form: the fields of [`KeptRecord`].
    First,
}

/// What the device keeps of a session, before its seal.
#[derive(serde::Serialize, serde::Deserialize)]
struct KeptRecord {
    form: KeptForm,
    user_id: Id<User>,
    display_name: ambre_core::Validated<ambre_core::DisplayName>,
    email: ambre_core::Email,
    refresh_token: http::Credential<http::RefreshToken>,
    /// The seed, in the one form a seed leaves its type in.
    words: Confidential<RecoveryWords>,
}

/// Who a kept session belongs to, as the page shows the person.
#[derive(Debug, Clone)]
pub(crate) struct KeptProfile {
    pub(crate) display_name: ambre_core::Validated<ambre_core::DisplayName>,
    pub(crate) email: ambre_core::Email,
}

/// A kept session, opened.
pub(crate) struct Kept {
    pub(crate) user_id: Id<User>,
    pub(crate) profile: KeptProfile,
    pub(crate) refresh_token: http::Credential<http::RefreshToken>,
    pub(crate) master_seed: MasterSeed,
}

/// The plaintext of the record of a session: `user_id` under `profile`, with
/// its `refresh_token` and its `seed`. The vault seals it. `None` when the
/// record does not encode, so nothing is kept. It leaves no freed copy of
/// its secrets behind (`ZK-011`).
pub(super) fn encode(
    user_id: Id<User>,
    profile: &KeptProfile,
    refresh_token: &http::Credential<http::RefreshToken>,
    seed: &MasterSeed,
) -> Option<Confidential<Plaintext>> {
    let record = KeptRecord {
        form: KeptForm::First,
        user_id,
        display_name: profile.display_name.clone(),
        email: profile.email.clone(),
        refresh_token: refresh_token.clone(),
        words: seed.recovery_words(),
    };
    sealed_plaintext(&record)
}

/// `record`, encoded once into a buffer of its exact size. A vector that
/// grows by doubling frees each buffer it outgrows unwiped. Each one holds a
/// prefix of the recovery words and the refresh token (audit `W710`).
fn sealed_plaintext(record: &KeptRecord) -> Option<Confidential<Plaintext>> {
    let size = postcard::serialize_with_flavor::<_, _, usize>(
        record,
        postcard::ser_flavors::Size::default(),
    )
    .ok()?;
    let mut bytes = vec![0u8; size];
    let written = postcard::to_slice(record, &mut bytes).map(|out| out.len());
    // The buffer is wiped on every path: it drops inside the wrapper.
    let plaintext = Confidential::<Plaintext>::new(bytes);
    (written == Ok(size)).then_some(plaintext)
}

/// The session the opened record `plaintext` holds, or `None` for a record
/// of another form, or one whose words spell no seed.
pub(super) fn decode(plaintext: &Confidential<Plaintext>) -> Option<Kept> {
    let record: KeptRecord = plaintext
        .with_plaintext(|bytes| postcard::from_bytes(bytes))
        .ok()?;
    if record.form != KeptForm::First {
        return None;
    }
    let master_seed = MasterSeed::from_recovery_words(&record.words).ok()?;
    Some(Kept {
        user_id: record.user_id,
        profile: KeptProfile {
            display_name: record.display_name,
            email: record.email,
        },
        refresh_token: record.refresh_token,
        master_seed,
    })
}

/// Which key a keep seals under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeviceKey {
    /// A new key: a sign-in. No record sealed before it opens under it.
    Fresh,
    /// The key the vault holds since the last keep or load, or a new one
    /// when it holds none.
    Held,
}

/// What a session ready to run keeps of itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keeping {
    /// Nothing: a development session (`SRV-328`).
    #[cfg_attr(
        all(not(feature = "dev-login"), not(test)),
        expect(dead_code, reason = "only the development sign-in keeps nothing")
    )]
    Nothing,
    /// The session, sealed under `DeviceKey`.
    Under(DeviceKey),
    /// The session the record holds already: a resume wrote it under the
    /// lock. A second write would land outside the lock, over a token another
    /// tab may have renewed since (`SRV-330`).
    #[cfg_attr(
        all(not(target_arch = "wasm32"), not(test)),
        expect(dead_code, reason = "only the worker resumes a kept session")
    )]
    Current,
}

/// What the vault read of the record.
pub(crate) enum Loaded {
    /// The device keeps no record.
    Absent,
    /// A record is kept, and its seal did not open.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(dead_code, reason = "only a WebCrypto seal fails to open")
    )]
    Unopened,
    /// The record, opened.
    Opened(Confidential<Plaintext>),
}

/// The vault of a host build: the record in memory. It keeps nothing past
/// the process, and a host test reads what a keep chose.
#[derive(Default)]
pub(crate) struct MemoryVault {
    pub(super) record: Option<Confidential<Plaintext>>,
    /// The key each keep sealed under, oldest first.
    keys: Vec<DeviceKey>,
}

impl MemoryVault {
    /// The session the vault keeps, opened.
    #[cfg(test)]
    pub(crate) fn kept(&self) -> Option<Kept> {
        self.record.as_ref().and_then(decode)
    }

    /// The key each keep sealed under, oldest first.
    #[cfg(test)]
    pub(crate) fn keys(&self) -> &[DeviceKey] {
        &self.keys
    }
}

/// The memory vault, and the lock that stands in for the lock of the origin.
/// Two workers of a host test that share it act as two tabs.
#[derive(Default)]
pub(crate) struct MemoryShared {
    pub(crate) vault: RefCell<MemoryVault>,
    gate: futures_util::lock::Mutex<()>,
}

/// Where the record lives.
#[derive(Clone)]
pub(crate) enum Vault {
    /// In memory, on a host build.
    #[cfg_attr(
        all(target_arch = "wasm32", not(test)),
        expect(dead_code, reason = "the worker keeps its session in IndexedDB")
    )]
    Memory(Rc<MemoryShared>),
    /// In IndexedDB, sealed by WebCrypto, in the worker.
    #[cfg(target_arch = "wasm32")]
    Web(web::WebVault),
}

impl Default for Vault {
    fn default() -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            Self::Web(web::WebVault::default())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::Memory(Rc::default())
        }
    }
}

impl Vault {
    /// Keeps `plaintext` under `key`, in place of any record. The write is
    /// queued: a sign-in waits for nothing.
    pub(super) fn keep(&self, plaintext: Confidential<Plaintext>, key: DeviceKey) {
        match self {
            Self::Memory(memory) => {
                let mut memory = memory.vault.borrow_mut();
                memory.record = Some(plaintext);
                memory.keys.push(key);
            }
            #[cfg(target_arch = "wasm32")]
            Self::Web(web) => web.enqueue(web::Op::Keep(plaintext, key)),
        }
    }

    /// Keeps `plaintext` under the key held, and returns once the write
    /// landed. A renewal calls it under the lock, so the next tab reads it.
    pub(super) async fn put(&self, plaintext: Confidential<Plaintext>) {
        match self {
            Self::Memory(_) => self.keep(plaintext, DeviceKey::Held),
            #[cfg(target_arch = "wasm32")]
            Self::Web(web) => {
                web.landed(web::Op::Keep(plaintext, DeviceKey::Held)).await;
            }
        }
    }

    /// Erases the record and the key it was sealed under. The write is
    /// queued.
    pub(super) fn erase(&self) {
        match self {
            Self::Memory(memory) => memory.vault.borrow_mut().record = None,
            #[cfg(target_arch = "wasm32")]
            Self::Web(web) => web.enqueue(web::Op::Erase),
        }
    }

    /// Erases the record, and returns once the write landed.
    pub(super) async fn erase_now(&self) {
        match self {
            Self::Memory(_) => self.erase(),
            #[cfg(target_arch = "wasm32")]
            Self::Web(web) => web.landed(web::Op::Erase).await,
        }
    }

    /// Erases the record under the lock every tab shares, and returns once
    /// the write landed. A renewal in flight holds that lock until it wrote
    /// its token, so the erase lands after it, never under it (`SRV-409`,
    /// audit `W626`).
    pub(crate) async fn erase_under_lock(&self) {
        self.exclusive(self.erase_now()).await;
    }

    /// The record the device keeps, opened. The vault holds its key for the
    /// next keep.
    pub(super) async fn load(&self) -> Loaded {
        match self {
            Self::Memory(memory) => match &memory.vault.borrow().record {
                Some(record) => Loaded::Opened(record.clone()),
                None => Loaded::Absent,
            },
            #[cfg(target_arch = "wasm32")]
            Self::Web(web) => web.load().await,
        }
    }

    /// Runs `critical` under the lock of the record, which every tab of the
    /// origin shares (`SRV-330`). The device keeps one record, whatever the
    /// account, so the lock is one per origin. A sign-in of another account
    /// and a renewal never write the record at once.
    pub(super) async fn exclusive<R>(&self, critical: impl Future<Output = R>) -> R {
        match self {
            Self::Memory(memory) => {
                let _turn = memory.gate.lock().await;
                critical.await
            }
            #[cfg(target_arch = "wasm32")]
            Self::Web(_) => web::exclusive(critical).await,
        }
    }
}

/// The kept session of a worker: where it lives, and who it is for.
#[derive(Default)]
pub(crate) struct KeptSession {
    pub(crate) vault: Vault,
    /// The profile of the session kept now. `None` while nothing is kept,
    /// so a renewal keeps nothing either.
    pub(super) profile: Option<KeptProfile>,
}

/// The vault of the worker: IndexedDB and WebCrypto.
#[cfg(target_arch = "wasm32")]
pub(crate) mod web {
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::rc::Rc;

    use ambre_core::{Confidential, Plaintext, StaticKey, StorageKeys};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    use super::{DeviceKey, Loaded};

    /// The one write a queue entry holds, and the resolver of the promise
    /// its writer waits on, if any.
    type Entry = (Op, Option<js_sys::Function>);

    /// The database, its one store and the one key of the record.
    const DATABASE: StaticKey<StorageKeys> = StaticKey::new("ambre-session");
    const STORE: StaticKey<StorageKeys> = StaticKey::new("session");
    const RECORD: StaticKey<StorageKeys> = StaticKey::new("kept");
    /// The Web Lock every tab of the origin takes before it renews the kept
    /// session (`SRV-330`). Like the database, it is a name of the origin.
    const LOCK: StaticKey<StorageKeys> = StaticKey::new("ambre-session-renewal");

    /// One write of the vault, applied in the order the worker asked.
    pub(crate) enum Op {
        Keep(Confidential<Plaintext>, DeviceKey),
        Erase,
    }

    /// Whether a task applies the writes now.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Drain {
        Idle,
        Busy,
    }

    /// The vault: the key it holds in memory, and the writes still to apply.
    #[derive(Clone)]
    pub(crate) struct WebVault {
        key: Rc<RefCell<Option<web_sys::CryptoKey>>>,
        queue: Rc<RefCell<VecDeque<Entry>>>,
        drain: Rc<Cell<Drain>>,
    }

    impl Default for WebVault {
        fn default() -> Self {
            Self {
                key: Rc::default(),
                queue: Rc::default(),
                drain: Rc::new(Cell::new(Drain::Idle)),
            }
        }
    }

    impl WebVault {
        /// Queues `op`. One task applies the writes one after the other, so
        /// an earlier refresh token never lands over a later one.
        pub(crate) fn enqueue(&self, op: Op) {
            self.push((op, None));
        }

        /// Queues `op`, and returns once it landed, after every write queued
        /// before it. A renewal waits on it under the lock of the record, so
        /// the next tab reads the token it wrote (`SRV-330`).
        pub(crate) async fn landed(&self, op: Op) {
            let mut done = None;
            let landed = js_sys::Promise::new(&mut |resolve, _reject| done = Some(resolve));
            self.push((op, done));
            let _ = JsFuture::from(landed).await;
        }

        fn push(&self, entry: Entry) {
            self.queue.borrow_mut().push_back(entry);
            if self.drain.get() == Drain::Busy {
                return;
            }
            self.drain.set(Drain::Busy);
            let vault = self.clone();
            crate::spawn(async move {
                loop {
                    let next = vault.queue.borrow_mut().pop_front();
                    let Some((op, done)) = next else { break };
                    if let Err(e) = vault.apply(op).await {
                        crate::log::warning!("Sync: the kept session was not written: {e:?}");
                    }
                    if let Some(done) = done {
                        let _ = done.call0(&JsValue::NULL);
                    }
                }
                vault.drain.set(Drain::Idle);
            });
        }

        async fn apply(&self, op: Op) -> Result<(), JsValue> {
            match op {
                Op::Keep(plaintext, choice) => {
                    let held = self.key.borrow().clone();
                    let key = match (choice, held) {
                        (DeviceKey::Held, Some(key)) => key,
                        (DeviceKey::Fresh, _) | (DeviceKey::Held, None) => fresh_key().await?,
                    };
                    *self.key.borrow_mut() = Some(key.clone());
                    let (iv, sealed) = seal(&key, &plaintext).await?;
                    let record = js_sys::Object::new();
                    js_sys::Reflect::set(&record, &"key".into(), &key)?;
                    js_sys::Reflect::set(&record, &"iv".into(), &iv)?;
                    js_sys::Reflect::set(&record, &"sealed".into(), &sealed)?;
                    write(|store| store.put_with_key(&record, &RECORD.as_str().into())).await
                }
                Op::Erase => {
                    *self.key.borrow_mut() = None;
                    write(|store| store.delete(&RECORD.as_str().into())).await
                }
            }
        }

        /// The record the device keeps, opened, and its key held for the
        /// next keep.
        pub(crate) async fn load(&self) -> Loaded {
            let found = async {
                let db = open().await?;
                let store = db
                    .transaction_with_str(STORE.as_str())?
                    .object_store(STORE.as_str())?;
                settle(&store.get(&RECORD.as_str().into())?).await
            };
            let record = match found.await {
                Ok(record) if record.is_undefined() || record.is_null() => return Loaded::Absent,
                Ok(record) => record,
                Err(e) => {
                    crate::log::warning!("Sync: the kept session did not read: {e:?}");
                    return Loaded::Absent;
                }
            };
            match self.open_record(&record).await {
                Ok(plaintext) => Loaded::Opened(plaintext),
                Err(e) => {
                    crate::log::warning!("Sync: the kept session did not open: {e:?}");
                    Loaded::Unopened
                }
            }
        }

        async fn open_record(&self, record: &JsValue) -> Result<Confidential<Plaintext>, JsValue> {
            let key: web_sys::CryptoKey =
                js_sys::Reflect::get(record, &"key".into())?.dyn_into()?;
            let iv: js_sys::Uint8Array = js_sys::Reflect::get(record, &"iv".into())?.dyn_into()?;
            let sealed: js_sys::ArrayBuffer =
                js_sys::Reflect::get(record, &"sealed".into())?.dyn_into()?;
            let plaintext = open_sealed(&key, &iv, &sealed).await?;
            *self.key.borrow_mut() = Some(key);
            Ok(plaintext)
        }
    }

    /// Runs `critical` under the exclusive Web Lock of the record. Every tab
    /// of the origin asks for the same lock, so one renewal runs at a time
    /// across them (`SRV-330`). A scope with no lock manager runs `critical`
    /// alone, with a warning: an older browser loses the order across tabs,
    /// and still renews. A `critical` dropped mid-way releases the lock too
    /// (`SRV-338`).
    pub(crate) async fn exclusive<R>(critical: impl std::future::Future<Output = R>) -> R {
        let held = match acquire().await {
            Ok(held) => Some(held),
            Err(e) => {
                crate::log::warning!("Sync: no lock across tabs, renewing alone: {e:?}");
                None
            }
        };
        let out = critical.await;
        if let Some(held) = held {
            held.release();
        }
        out
    }

    /// Runs `critical` under the Web Lock of the record, or fails when the
    /// scope has no lock manager. The wasm-tier tests of `SRV-330` and
    /// `SRV-338` read it, since the fallback of [`exclusive`] would hide a missing lock.
    #[doc(hidden)]
    pub async fn strictly_exclusive<R>(
        critical: impl std::future::Future<Output = R>,
    ) -> Result<R, JsValue> {
        let held = acquire().await?;
        let out = critical.await;
        held.release();
        Ok(out)
    }

    /// A Web Lock asked for, or granted. The guard holds the sender of a
    /// one-shot channel. A task that [`acquire`] spawns waits on its receiver,
    /// then settles the promise the lock waits on, which releases the lock.
    ///
    /// The Sync worker writes no destructor (`ARCH-015`), so no destructor of
    /// ours can release the lock. The receiver wakes on both paths instead:
    /// [`HeldLock::release`] sends, and a critical future dropped mid-way
    /// drops the sender, which cancels the channel (`SRV-338`). Without that
    /// task, a dropped renewal kept the lock until the worker ended, and every
    /// other tab of the origin waited.
    struct HeldLock {
        done: futures_channel::oneshot::Sender<()>,
    }

    impl HeldLock {
        /// Releases the lock, so the next tab that asks for it is granted.
        fn release(self) {
            // An error means the task already ended, so nothing holds the lock.
            let _ = self.done.send(());
        }
    }

    /// Asks the lock manager of the scope for [`LOCK`], exclusive, and waits
    /// until it is granted. `web-sys` puts the Web Locks API behind its
    /// unstable flag, so the call goes through the object itself.
    async fn acquire() -> Result<HeldLock, JsValue> {
        let navigator = js_sys::Reflect::get(&js_sys::global(), &"navigator".into())?;
        let locks = js_sys::Reflect::get(&navigator, &"locks".into())?;
        if locks.is_undefined() || locks.is_null() {
            return Err(JsValue::from_str("no lock manager"));
        }
        let request: js_sys::Function =
            js_sys::Reflect::get(&locks, &"request".into())?.dyn_into()?;
        let mut release = None;
        let held = js_sys::Promise::new(&mut |resolve, _reject| release = Some(resolve));
        let mut grant = None;
        let granted = js_sys::Promise::new(&mut |resolve, _reject| grant = Some(resolve));
        let (Some(release), Some(grant)) = (release, grant) else {
            return Err(JsValue::from_str("a promise gave no resolver"));
        };
        // The manager calls this once the lock is free, and holds the lock
        // until the promise it returns settles.
        let on_grant = wasm_bindgen::closure::Closure::once_into_js(move |_lock: JsValue| {
            let _ = grant.call0(&JsValue::NULL);
            JsValue::from(held)
        });
        let options = js_sys::Object::new();
        js_sys::Reflect::set(&options, &"mode".into(), &"exclusive".into())?;
        // The task settles `held` once the guard sends or drops. A guard
        // dropped before the grant settles it early, so the manager releases
        // the lock as soon as it grants it.
        let (done, ended) = futures_channel::oneshot::channel::<()>();
        crate::spawn(async move {
            let _ = ended.await;
            let _ = release.call0(&JsValue::NULL);
        });
        let guard = HeldLock { done };
        request.call3(&locks, &LOCK.as_str().into(), &options, &on_grant)?;
        JsFuture::from(granted).await?;
        Ok(guard)
    }

    /// The global scope of the worker.
    fn scope() -> Result<web_sys::WorkerGlobalScope, JsValue> {
        js_sys::global().dyn_into().map_err(JsValue::from)
    }

    fn subtle() -> Result<web_sys::SubtleCrypto, JsValue> {
        Ok(scope()?.crypto()?.subtle())
    }

    /// A promise that settles with the result of `request`.
    fn settle(request: &web_sys::IdbRequest) -> JsFuture {
        let request = request.clone();
        JsFuture::from(js_sys::Promise::new(&mut |resolve, reject| {
            let done = request.clone();
            let ok = wasm_bindgen::closure::Closure::once_into_js(move || {
                let _ = resolve.call1(&JsValue::NULL, &done.result().unwrap_or_default());
            });
            let failed = wasm_bindgen::closure::Closure::once_into_js(move || {
                let _ = reject.call0(&JsValue::NULL);
            });
            request.set_onsuccess(Some(ok.unchecked_ref()));
            request.set_onerror(Some(failed.unchecked_ref()));
        }))
    }

    /// Opens the database, creating its store on the first open.
    async fn open() -> Result<web_sys::IdbDatabase, JsValue> {
        let factory = scope()?
            .indexed_db()?
            .ok_or_else(|| JsValue::from_str("no IndexedDB"))?;
        let request = factory.open_with_u32(DATABASE.as_str(), 1)?;
        let upgrading = request.clone();
        let upgrade = wasm_bindgen::closure::Closure::once_into_js(move || {
            if let Ok(db) = upgrading
                .result()
                .and_then(|db| db.dyn_into::<web_sys::IdbDatabase>())
                && !db.object_store_names().contains(STORE.as_str())
            {
                let _ = db.create_object_store(STORE.as_str());
            }
        });
        request.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
        settle(&request).await?.dyn_into()
    }

    /// Runs `change` on the store in a transaction that writes, and waits
    /// until the transaction commits: a reload right after it finds the
    /// change.
    async fn write(
        change: impl FnOnce(&web_sys::IdbObjectStore) -> Result<web_sys::IdbRequest, JsValue>,
    ) -> Result<(), JsValue> {
        let db = open().await?;
        let tx = db.transaction_with_str_and_mode(
            STORE.as_str(),
            web_sys::IdbTransactionMode::Readwrite,
        )?;
        let committed = JsFuture::from(js_sys::Promise::new(&mut |resolve, reject| {
            let ok = wasm_bindgen::closure::Closure::once_into_js(move || {
                let _ = resolve.call0(&JsValue::NULL);
            });
            let failed = reject.clone();
            let error = wasm_bindgen::closure::Closure::once_into_js(move || {
                let _ = failed.call0(&JsValue::NULL);
            });
            let aborted = wasm_bindgen::closure::Closure::once_into_js(move || {
                let _ = reject.call0(&JsValue::NULL);
            });
            tx.set_oncomplete(Some(ok.unchecked_ref()));
            tx.set_onerror(Some(error.unchecked_ref()));
            tx.set_onabort(Some(aborted.unchecked_ref()));
        }));
        change(&tx.object_store(STORE.as_str())?)?;
        committed.await.map(|_| ())
    }

    /// A new AES-GCM key of 256 bits. It cannot be exported: no code of the
    /// page reads its bytes, and IndexedDB stores the key object alone.
    async fn fresh_key() -> Result<web_sys::CryptoKey, JsValue> {
        let params = web_sys::AesKeyGenParams::new("AES-GCM", 256);
        let usages = js_sys::Array::of2(&"encrypt".into(), &"decrypt".into());
        let key =
            JsFuture::from(subtle()?.generate_key_with_object(&params, false, &usages)?).await?;
        key.dyn_into()
    }

    /// Seals `plaintext` under `key`, with a fresh nonce of 96 bits. The
    /// copy handed to WebCrypto is wiped once WebCrypto took its own.
    async fn seal(
        key: &web_sys::CryptoKey,
        plaintext: &Confidential<Plaintext>,
    ) -> Result<(js_sys::Uint8Array, JsValue), JsValue> {
        let iv = js_sys::Uint8Array::new_with_length(12);
        scope()?
            .crypto()?
            .get_random_values_with_array_buffer_view(&iv)?;
        let params = web_sys::AesGcmParams::new("AES-GCM", &iv);
        // A copy on the JS heap, no view of the memory of this instance,
        // which WebCrypto may refuse. WebCrypto takes its own copy at the
        // call, so this one is wiped at once.
        let sealing = plaintext.with_plaintext(|bytes| {
            let data = js_sys::Uint8Array::new_with_length(bytes.len().try_into().unwrap_or(0));
            data.copy_from(bytes);
            let promise = subtle().and_then(|subtle| {
                subtle.encrypt_with_object_and_buffer_source(&params, key, &data)
            });
            data.fill(0, 0, data.length());
            promise
        })?;
        let sealed = JsFuture::from(sealing).await?;
        Ok((iv, sealed))
    }

    /// Opens `sealed` under `key` and `iv`. The JS copy of the plaintext is
    /// wiped once the worker holds its own.
    async fn open_sealed(
        key: &web_sys::CryptoKey,
        iv: &js_sys::Uint8Array,
        sealed: &js_sys::ArrayBuffer,
    ) -> Result<Confidential<Plaintext>, JsValue> {
        let params = web_sys::AesGcmParams::new("AES-GCM", iv);
        let opened =
            JsFuture::from(subtle()?.decrypt_with_object_and_buffer_source(&params, key, sealed)?)
                .await?;
        let view = js_sys::Uint8Array::new(&opened);
        let plaintext = Confidential::<Plaintext>::new(view.to_vec());
        view.fill(0, 0, view.length());
        Ok(plaintext)
    }
}
