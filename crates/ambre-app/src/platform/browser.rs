//! The browser glue of the launcher: storage, workers, theme and page listeners.

use super::super::*;
#[cfg(test)]
use super::file_open::landing_of;
use ambre_bus::start::WorkerPost;
use ambre_core::Payload;

/// localStorage key holding the reader's own locale tag, empty for none
/// (`ambre-spec-locale.md` section 3). It lives on the device and in no
/// document.
const READER_LOCALE_KEY: ambre_core::StaticKey<ambre_core::StorageKeys> =
    ambre_core::StaticKey::new("ambre.reader_locale");

/// The reader's own locale and convention. The first run reads the browser's
/// language once and stores it, so a later boot reads the device's setting
/// and never the machine again (`LOCALE-012`). A store that cannot be read
/// gives the first-run reading, unstored.
pub(crate) fn reader_locale() -> ambre_client_core::ReaderLocale {
    let Some(window) = web_sys::window() else {
        return ambre_client_core::ReaderLocale::default();
    };
    let storage = window.local_storage().ok().flatten();
    let stored = storage
        .as_ref()
        .and_then(|s| s.get_item(READER_LOCALE_KEY.as_str()).ok().flatten());
    if let Some(tag) = stored {
        return ambre_client_core::ReaderLocale {
            own: ambre_client_core::DocumentLocale::from_register(Some(tag.as_str())),
            convention: ambre_client_core::NumberConvention::default(),
        };
    }
    // The browser's language, read once; a malformed one is no locale.
    let reader = ambre_client_core::ReaderLocale {
        own: ambre_client_core::DocumentLocale::from_register(
            window.navigator().language().as_deref(),
        ),
        convention: ambre_client_core::NumberConvention::default(),
    };
    if let Some(storage) = storage {
        let _ = storage.set_item(
            READER_LOCALE_KEY.as_str(),
            reader.own.as_str().unwrap_or_default(),
        );
    }
    reader
}

/// Reload the page, so every view draws its words again in the interface
/// language (`SETTINGS-048`).
pub(crate) fn reload() {
    if let Some(window) = web_sys::window() {
        let _ = window.location().reload();
    }
}

/// The browser's language, read with no wait. A malformed tag is none.
pub(crate) fn browser_language() -> ambre_client_core::DocumentLocale {
    ambre_client_core::DocumentLocale::from_register(
        web_sys::window()
            .and_then(|window| window.navigator().language())
            .as_deref(),
    )
}

/// localStorage key of the boot hint: the theme and the interface language
/// of the account, in the clear, read before the unlock (`SETTINGS-028`).
const BOOT_HINT_KEY: ambre_core::StaticKey<ambre_core::StorageKeys> =
    ambre_core::StaticKey::new("ambre.boot_hint");

/// The boot hint this device keeps, or `None` for a fresh device, a
/// signed-out one or a hint of another version. Read with no wait
/// (`SETTINGS-034`).
pub(crate) fn boot_hint() -> Option<ambre_client_core::BootHint> {
    let text = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(BOOT_HINT_KEY.as_str()).ok().flatten())?;
    ambre_client_core::BootHint::decode(&ambre_client_core::BootHintText::new(text))
}

/// Keeps `hint` on this device, and nowhere else (`SETTINGS-029`).
pub(crate) fn keep_boot_hint(hint: &ambre_client_core::BootHint) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let _ = storage.set_item(BOOT_HINT_KEY.as_str(), hint.encode().as_str());
    }
}

/// Deletes the boot hint: the device signs out (`SETTINGS-039`).
pub(crate) fn forget_boot_hint() {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let _ = storage.remove_item(BOOT_HINT_KEY.as_str());
    }
}

/// Moves both halves of the theme to `theme`, as a switch does.
pub(crate) fn set_theme(control: &ambre_canvas::ThemeControl, theme: ambre_canvas::Theme) {
    control.set(theme);
    apply_theme_attr(theme);
}

/// The word this browser keeps under `key`, or `None` when the store refuses
/// or holds nothing. A view setting kept on the device, such as the side of
/// the context panel (`ambre-spec-shell.md` section 5), reads through here.
pub(crate) fn stored_word(key: ambre_core::StaticKey<ambre_core::StorageKeys>) -> Option<String> {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(key.as_str()).ok().flatten())
}

/// Keep the word of a setting under `key` on this browser, as the device's
/// own copy of an account choice. A refused write keeps nothing.
pub(crate) fn keep_setting_word(
    key: ambre_core::StaticKey<ambre_core::StorageKeys>,
    word: &ambre_client_core::SettingWord,
) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let _ = storage.set_item(key.as_str(), word.as_str());
    }
}

/// Keep `word` under `key` on this browser. A refused write keeps nothing.
pub(crate) fn keep_word(key: ambre_core::StaticKey<ambre_core::StorageKeys>, word: &str) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let _ = storage.set_item(key.as_str(), word);
    }
}

/// The device of `kind` that the member chose for a call on this browser. The choice lives on
/// the device and in no document, since a list of devices nearly names a machine (`ZK-026`).
pub(crate) fn device_choice(
    kind: ambre_murmure::ui::call_devices::DeviceKind,
) -> ambre_murmure::ui::call_devices::DeviceChoice {
    let id = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(kind.storage_key().as_str()).ok().flatten())
        .map(ambre_core::Opaque::<ambre_murmure::ui::call_devices::DeviceIds>::new);
    ambre_murmure::ui::call_devices::DeviceChoice::from_stored(id)
}

/// Keeps `choice` of `kind` on this browser. The default device removes the entry.
pub(crate) fn keep_device_choice(
    kind: ambre_murmure::ui::call_devices::DeviceKind,
    choice: &ambre_murmure::ui::call_devices::DeviceChoice,
) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let key = kind.storage_key();
        let _ = match choice.stored() {
            Some(id) => storage.set_item(key.as_str(), id.as_str()),
            None => storage.remove_item(key.as_str()),
        };
    }
}

/// The audio-only switch the local storage of this browser holds (the Murmure calls spec,
/// section 3, audio only).
pub(crate) fn stored_audio_only() -> ambre_murmure::ui::call_devices::AudioOnly {
    let key = ambre_murmure::ui::call_devices::AudioOnly::storage_key();
    let text = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(key.as_str()).ok().flatten());
    ambre_murmure::ui::call_devices::AudioOnly::from_stored(text.as_deref())
}

/// Keeps `switch` on this browser, and nowhere else. Off removes the entry.
pub(crate) fn keep_audio_only(switch: ambre_murmure::ui::call_devices::AudioOnly) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let key = ambre_murmure::ui::call_devices::AudioOnly::storage_key();
        let _ = match switch.to_stored() {
            Some(word) => storage.set_item(key.as_str(), word),
            None => storage.remove_item(key.as_str()),
        };
    }
}

/// The volumes of a call the local storage of this browser holds (the Murmure calls spec,
/// section 3, the volumes).
pub(crate) fn stored_volumes() -> ambre_murmure::ui::call_volumes::Volumes {
    let key = ambre_murmure::ui::call_volumes::Volumes::storage_key();
    let text = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(key.as_str()).ok().flatten());
    ambre_murmure::ui::call_volumes::Volumes::from_stored(text.as_deref())
}

/// Keeps `volumes` on this browser, and nowhere else.
pub(crate) fn keep_volumes(volumes: &ambre_murmure::ui::call_volumes::Volumes) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let key = ambre_murmure::ui::call_volumes::Volumes::storage_key();
        let _ = storage.set_item(key.as_str(), &volumes.to_stored());
    }
}

/// Forgets the volumes of a call at a sign-out. Each entry names a member
/// of a call, which the next person on the profile would read (`RESID-043`,
/// audit `W416`).
pub(crate) fn forget_volumes() {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let key = ambre_murmure::ui::call_volumes::Volumes::storage_key();
        let _ = storage.remove_item(key.as_str());
    }
}

/// The gain of the microphone the local storage of this browser holds.
pub(crate) fn stored_gain() -> ambre_murmure::ui::call_volumes::Gain {
    let key = ambre_murmure::ui::call_volumes::Gain::storage_key();
    let text = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(key.as_str()).ok().flatten());
    ambre_murmure::ui::call_volumes::Gain::from_stored(text.as_deref())
}

/// Keeps `gain` on this browser, and nowhere else. The automatic gain removes the entry.
pub(crate) fn keep_gain(gain: ambre_murmure::ui::call_volumes::Gain) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let key = ambre_murmure::ui::call_volumes::Gain::storage_key();
        let _ = match gain.to_stored() {
            Some(text) => storage.set_item(key.as_str(), &text),
            None => storage.remove_item(key.as_str()),
        };
    }
}

// The storage half of the development sign-in (`dev_login.rs`, `ZK-045`):
// `UI-THREAD-004` names this file as its persistence path.

/// localStorage key holding the active dev username, so a refresh
/// re-establishes the dev session without `?user=` in the URL. The
/// post-build hook reads these bytes in a release wasm as the mark of the
/// development sign-in, so a rename moves `scripts/trunk_post_build.py` too.
#[cfg(feature = "dev-login")]
const DEV_USER_KEY: ambre_core::StaticKey<ambre_core::StorageKeys> =
    ambre_core::StaticKey::new("ambre.dev_user");

/// Read the dev username remembered from a prior session, if any. `None`
/// when no name is stored, or when the stored text breaks the rule of a
/// display name.
#[cfg(feature = "dev-login")]
pub(crate) fn stored_dev_user() -> Option<ambre_core::Validated<ambre_core::DisplayName>> {
    web_sys::window()?
        .local_storage()
        .ok()
        .flatten()?
        .get_item(DEV_USER_KEY.as_str())
        .ok()
        .flatten()
        .and_then(|u| ambre_core::Validated::<ambre_core::DisplayName>::parse(u.trim()).ok())
}

/// Remember `username` as the active dev identity. The derived keys are
/// never stored, only the name they are derived from again.
#[cfg(feature = "dev-login")]
pub(crate) fn remember_dev_user(username: &ambre_core::Validated<ambre_core::DisplayName>) {
    if let Some(Ok(Some(storage))) = web_sys::window().map(|w| w.local_storage()) {
        let _ = storage.set_item(DEV_USER_KEY.as_str(), username.as_str());
    }
}

/// Forget the remembered dev identity, so the next boot signs no one in.
#[cfg(feature = "dev-login")]
pub(crate) fn forget_dev_user() {
    if let Some(Ok(Some(storage))) = web_sys::window().map(|w| w.local_storage()) {
        let _ = storage.remove_item(DEV_USER_KEY.as_str());
    }
}

/// A script the page ships for a worker, whose address the post-build hook
/// writes into a meta of the page (`scripts/trunk_post_build.py`). `filehash`
/// hashes each name (Trunk.toml), so no code can spell one.
#[derive(Clone, Copy)]
enum WorkerScript {
    /// The Sync worker's loader. Trunk builds `ambre-sync` as a separate
    /// `data-type="worker"` wasm artifact, and emits this `importScripts`-based
    /// loader. The loader is a CLASSIC worker: it calls `wasm_bindgen(...)`,
    /// which creates the worker's own shared `WebAssembly.Memory` and runs
    /// `#[wasm_bindgen(start)]`.
    Sync,
    /// The call worker's loader, a third instance spawned for one call.
    Call,
    /// The module script of each thread of the Main instance. It imports the
    /// Main glue, so a thread shares the page's memory. It is a file of the
    /// build, so the content policy admits no `blob:` worker (`SRV-260`).
    Thread,
}

/// The address of `script`, read off its meta. `None` when the page carries
/// no address.
fn worker_url(script: WorkerScript) -> Option<String> {
    let selector = match script {
        WorkerScript::Sync => r#"meta[name="ambre-sync-worker"]"#,
        WorkerScript::Call => r#"meta[name="ambre-call-worker"]"#,
        WorkerScript::Thread => r#"meta[name="ambre-thread-worker"]"#,
    };
    web_sys::window()?
        .document()?
        .query_selector(selector)
        .ok()??
        .get_attribute("content")
        .filter(|url| !url.is_empty())
}

/// Names the shipped thread script to every thread the Main instance spawns
/// after this call. Without it `wasm_thread` builds the script as a `blob:`
/// address, which the content policy of the page refuses (`SRV-260`). So a
/// page that names no script logs the cause before its first spawn fails.
pub(crate) fn name_thread_script() {
    match worker_url(WorkerScript::Thread) {
        Some(url) => wasm_thread::Builder::new()
            .worker_script_url(url)
            .set_default(),
        None => tracing::error!("the page carries no thread script address"),
    }
}

/// Spawns the call worker of one call: a third instance, with its own memory, which holds
/// the keys of that call alone (`ARCH-001`, `CALL-004`). The call client terminates it once
/// it erased them.
#[expect(
    clippy::expect_used,
    reason = "a page that names no call worker was built without it, and the failure is loud"
)]
pub(crate) fn spawn_call_worker() -> web_sys::Worker {
    let url = worker_url(WorkerScript::Call).expect("the page carries no call worker address");
    web_sys::Worker::new(&url).expect("failed to spawn the call worker")
}

/// As [`post_to_worker`], with `port` moved to the worker beside the bytes. The join of a
/// call hands the Sync worker its end of the channel this way (`CALL-064`).
pub(crate) fn post_to_worker_with_port(
    worker: &web_sys::Worker,
    post: &Payload<WorkerPost>,
    port: Option<&web_sys::MessagePort>,
) {
    let bytes = post.as_bytes();
    let array = js_sys::Uint8Array::new_with_length(bytes.len() as u32);
    array.copy_from(bytes);
    let buffer = array.buffer();
    let transfer = js_sys::Array::of1(&buffer);
    if let Some(port) = port {
        transfer.push(port);
    }
    if let Err(e) = worker.post_message_with_transfer(&buffer, &transfer) {
        tracing::warn!("[UI->Sync] postMessage to Sync worker failed: {e:?}");
    }
}

/// Fetch the server's public auth config (`GET /api/auth/config`) and return
/// its `dev_mode` flag. Same-origin, unauthenticated; on any failure (network,
/// non-JSON, missing field) it defaults to `false`, so production falls back to
/// the OIDC sign-in affordance.
pub(crate) async fn fetch_dev_mode() -> bool {
    async fn inner() -> Option<wasm_bindgen::JsValue> {
        let window = web_sys::window()?;
        let req = web_sys::Request::new_with_str("/api/auth/config").ok()?;
        let resp_val = wasm_bindgen_futures::JsFuture::from(window.fetch_with_request(&req))
            .await
            .ok()?;
        let resp: web_sys::Response = resp_val.dyn_into().ok()?;
        let json = wasm_bindgen_futures::JsFuture::from(resp.json().ok()?)
            .await
            .ok()?;
        js_sys::Reflect::get(&json, &"dev_mode".into()).ok()
    }
    inner().await.and_then(|flag| flag.as_bool()) == Some(true)
}

/// The main side of the Sync -> Logic channel. An event from the Sync worker
/// is lossless (a CRDT delta, a service answer), and the main thread may not
/// wait for room (`ARCH-021`). So what the channel cannot take waits in the
/// backlog, and the relay offers it again each frame (`BUS-025`). Shared by
/// the worker's `onmessage` and the relay, both on the main thread.
pub(crate) type SyncInbox = Rc<RefCell<ambre_bus::conduit::Backlog<LogicEvent>>>;

#[expect(
    clippy::expect_used,
    reason = "a client without its Sync worker cannot reach the relay at all"
)]
pub(crate) fn spawn_sync_worker(
    to_logic: SyncInbox,
    start: Rc<RefCell<ambre_bus::start::StartGate>>,
) -> web_sys::Worker {
    // Classic worker (the Trunk loader uses `importScripts`); not a module worker.
    let url = worker_url(WorkerScript::Sync).expect("the page carries no Sync worker address");
    let worker = web_sys::Worker::new(&url).expect("failed to spawn Sync worker");
    let to_worker = worker.clone();

    let onmessage =
        Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |e: web_sys::MessageEvent| {
            let post = Payload::<WorkerPost>::new(js_sys::Uint8Array::new(&e.data()).to_vec());
            // The worker's announcement opens the gate, so the relay starts
            // draining the commands held for it (`SYNC-057`).
            if start.borrow_mut().read(&post).is_none() {
                return;
            }
            match postcard::from_bytes::<LogicEvent>(post.as_bytes()) {
                Ok(event) => {
                    // A signal of a call goes to the call client, never to Logic.
                    let Some(event) = crate::call::heard(event) else {
                        return;
                    };
                    to_logic.borrow_mut().push(event);
                    // A hidden page draws no frame, so the hold is asked here
                    // too, not only by the relay.
                    relay_pressure(&to_logic, &to_worker);
                }
                Err(err) => tracing::error!("[Sync->UI] failed to decode LogicEvent: {err}"),
            }
        });
    worker.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
    // Leak the closure: it lives for the whole session (the worker never stops).
    onmessage.forget();
    // A worker that aborts closes no queue: its trap reaches this side as an
    // error event alone, and the page latches its terminal screen (`ARCH-014`).
    let onerror = Closure::<dyn FnMut(web_sys::Event)>::new(|_: web_sys::Event| {
        let reason = "the Sync worker failed";
        tracing::error!("{reason}");
        ambre_canvas::signal_fatal(reason);
    });
    worker.set_onerror(Some(onerror.as_ref().unchecked_ref()));
    onerror.forget();
    worker
}

/// Tells the Sync worker to stop or resume reading the relay, once per crossing
/// of a mark of the inbox (`SYNC-059`).
pub(crate) fn relay_pressure(inbox: &SyncInbox, worker: &web_sys::Worker) {
    let cmd = match inbox.borrow_mut().pressure() {
        Some(ambre_bus::conduit::Pressure::Hold) => SyncCommand::HoldInbound,
        Some(ambre_bus::conduit::Pressure::Release) => SyncCommand::ReleaseInbound,
        None => return,
    };
    match postcard::to_allocvec(&cmd) {
        Ok(bytes) => post_to_worker(worker, &Payload::<WorkerPost>::new(bytes)),
        Err(e) => tracing::error!("[UI->Sync] failed to encode {cmd:?}: {e}"),
    }
}

/// Encode-free postMessage of `post` to the Sync worker, transferring the
/// backing `ArrayBuffer` (zero-copy move, no structured clone of the payload).
pub(crate) fn post_to_worker(worker: &web_sys::Worker, post: &Payload<WorkerPost>) {
    post_to_worker_with_port(worker, post, None);
}

/// Inject the generated token stylesheet (`theme.css`) into `<head>` and set the
/// initial `data-theme`. The chrome then reads colours/spacings as CSS custom
/// properties; the canvas reads the matching `Palette` -- one source, `tokens.ron`.
pub(crate) fn inject_theme(theme: ambre_canvas::Theme) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if let Ok(Some(head)) = document.query_selector("head")
        && let Ok(style) = document.create_element("style")
    {
        style.set_id("ambre-theme");
        style.set_text_content(Some(ambre_canvas::theme::THEME_CSS));
        let _ = head.append_child(&style);
    }
    apply_theme_attr(theme);
}

ambre_core::define_flag! {
    /// The colour scheme the system asks of a page (`prefers-color-scheme`).
    pub(crate) enum SystemScheme {
        /// The system asks for light pages, or answers nothing.
        Light,
        /// The system asks for dark pages.
        Dark,
    }
}

/// The theme a page boots in: the one the system asks for (`UI-THREAD-065`).
/// The scheme is the one argument, so no theme a session stored reaches the
/// boot (`UI-THREAD-066`).
pub(crate) fn boot_theme(scheme: SystemScheme) -> ambre_canvas::Theme {
    match scheme {
        SystemScheme::Light => ambre_canvas::Theme::Light,
        SystemScheme::Dark => ambre_canvas::Theme::Dark,
    }
}

/// The colour scheme the browser reports for the system. A browser that
/// answers nothing reads as light, the unmarked set of the stylesheet.
pub(crate) fn system_scheme() -> SystemScheme {
    let dark = web_sys::window()
        .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
        .is_some_and(|query| query.matches());
    if dark {
        SystemScheme::Dark
    } else {
        SystemScheme::Light
    }
}

/// Flip the theme for both halves at once, and return the new one.
///
/// The control is what the canvas reads on its next frame; the attribute is
/// what the stylesheet keys on. One act sets both (`UI-THREAD-032`).
pub(crate) fn switch_theme(control: &ambre_canvas::ThemeControl) -> ambre_canvas::Theme {
    let next = control.toggle();
    apply_theme_attr(next);
    next
}

/// Set the document element's `data-theme`, switching the active CSS custom-property
/// set (`:root` light vs `:root[data-theme="dark"]`).
pub(crate) fn apply_theme_attr(theme: ambre_canvas::Theme) {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = el.set_attribute("data-theme", theme.data_attr());
    }
}

/// The canvases a right-click opens the DOM menu on: the content's, and the
/// thread's of a Murmure page.
pub(crate) const MENU_CANVASES: [ambre_core::StaticKey<ambre_core::Canvases>; 2] = [
    ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT,
    crate::host::THREAD_CANVAS,
];

/// Listen for `contextmenu` on the document. A right-click on one of the
/// `MENU_CANVASES` opens the DOM context menu at the click point, and the
/// browser menu stays shut. The document holds the listener, since a panel
/// mounts its canvas later. While `silent` holds, a right-click opens nothing:
/// a presenting board shows no editing surface.
///
/// While `placed` holds, the page already placed the menu at a point of its
/// own, from a long press or a key. The event then only keeps the browser
/// menu shut, since its point is not the page's. A key's event lands on
/// whatever holds the focus, the text pipe or the body as well as a canvas.
pub(crate) fn install_canvas_context_menu(
    ctx_menu: RwSignal<Option<ambre_core::Point<ambre_core::Px<ambre_core::Css>>>>,
    silent: Signal<bool>,
    placed: Signal<bool>,
) {
    let cb = Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |e: web_sys::MouseEvent| {
        // The document keeps the listener past the owner of the signals.
        // Once they are gone, the browser keeps its menu.
        let (Some(placed), Some(silent)) = (placed.try_get_untracked(), silent.try_get_untracked())
        else {
            return;
        };
        let on_canvas = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|el| {
                let id = el.id();
                MENU_CANVASES.iter().any(|canvas| canvas.as_str() == id)
            });
        if !on_canvas && !placed {
            return;
        }
        e.prevent_default();
        if silent || placed {
            return;
        }
        ctx_menu.set(Some(ambre_core::Point::new(
            ambre_core::Px::<ambre_core::Css>::new(e.client_x() as f32),
            ambre_core::Px::<ambre_core::Css>::new(e.client_y() as f32),
        )));
    });
    let _ = leptos::prelude::document()
        .add_event_listener_with_callback("contextmenu", cb.as_ref().unchecked_ref());
    cb.forget();
}

/// Attach the file drop to a board's canvas: a file dropped on it reaches the
/// board's importer at the point it landed. The canvas pointer is read here
/// and in the host alone (`UI-THREAD-001`).
pub(crate) fn install_board_file_drop(
    dropped: RwSignal<Option<toile_chrome::DroppedFile>>,
    toasts: Toasts,
) {
    Effect::new(move |_| {
        let Some(canvas) = leptos::prelude::document()
            .get_element_by_id(ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str())
        else {
            return;
        };
        // Without a `dragover` that prevents the default, the browser navigates
        // away to the dropped file and the drop never fires.
        let over = Closure::<dyn FnMut(web_sys::DragEvent)>::new(|e: web_sys::DragEvent| {
            e.prevent_default();
        });
        let _ = canvas.add_event_listener_with_callback("dragover", over.as_ref().unchecked_ref());
        over.forget();

        let cb = Closure::<dyn FnMut(web_sys::DragEvent)>::new(move |e: web_sys::DragEvent| {
            e.prevent_default();
            let Some(file) = e
                .data_transfer()
                .and_then(|dt| dt.files())
                .and_then(|fs| fs.get(0))
            else {
                return;
            };
            let at = ambre_draw::Point::new(f64::from(e.offset_x()), f64::from(e.offset_y()));
            toile_chrome::import_dropped_file(file, at, dropped, toasts);
        });
        let _ = canvas.add_event_listener_with_callback("drop", cb.as_ref().unchecked_ref());
        cb.forget();
    });
}

/// Attach the file drop to a channel's canvas: each file dropped on it is
/// read, and the channel's region uploads it for the draft
/// (`ambre-spec-murmure-attachments.md`). A thread takes its files through
/// the attach of its composer alone, so its canvas takes no drop.
pub(crate) fn install_murmure_file_drop(relay: ambre_murmure::chrome::MurmureRelay) {
    Effect::new(move |_| {
        let Some(canvas) = leptos::prelude::document()
            .get_element_by_id(ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str())
        else {
            return;
        };
        // Without a `dragover` that prevents the default, the browser navigates
        // away to the dropped file and the drop never fires.
        let over = Closure::<dyn FnMut(web_sys::DragEvent)>::new(|e: web_sys::DragEvent| {
            e.prevent_default();
        });
        let _ = canvas.add_event_listener_with_callback("dragover", over.as_ref().unchecked_ref());
        over.forget();

        let cb = Closure::<dyn FnMut(web_sys::DragEvent)>::new(move |e: web_sys::DragEvent| {
            e.prevent_default();
            let Some(files) = e.data_transfer().and_then(|dt| dt.files()) else {
                return;
            };
            for file in (0..files.length()).filter_map(|i| files.get(i)) {
                hand_file(relay, ambre_murmure::Region::Channel, file);
            }
        });
        let _ = canvas.add_event_listener_with_callback("drop", cb.as_ref().unchecked_ref());
        cb.forget();
    });
}

/// Read `file`, and hand it to `region`, which uploads it for the draft its
/// composer shows. A drop and the attach control of each composer share it
/// (the Murmure composer spec, the frame and the box of a thread).
pub(crate) fn hand_file(
    relay: ambre_murmure::chrome::MurmureRelay,
    region: ambre_murmure::Region,
    file: web_sys::File,
) {
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(buf) = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await else {
            tracing::warn!("Murmure: a picked file could not be read");
            return;
        };
        let picked = ambre_murmure::ui::uploads::PickedFile {
            name: file.name(),
            media_type: ambre_bus::MediaType::new(file.type_()),
            data: js_sys::Uint8Array::new(&buf).to_vec().into(),
        };
        relay.drop_file(region, picked);
    });
}

/// Whether a keyboard event targets an editable element: a text `<input>`, a
/// `<textarea>`, or a contenteditable host. A bare tool chord must not steal
/// such an event (`toile-tools`). The pure decision lives in
/// `ambre_toile::ui::palette::is_editable_tag` (host-tested); this only reads the
/// tag name and contenteditable flag off the event target.
fn target_is_editable(event: &web_sys::KeyboardEvent) -> bool {
    use wasm_bindgen::JsCast;
    let Some(target) = event.target() else {
        return false;
    };
    // A board's keyboard pipe is a textarea. While no editor is open it is not
    // typed text, so a bare tool key still arms its tool.
    let typing = target
        .dyn_ref::<web_sys::Element>()
        .and_then(|el| el.get_attribute(ambre_canvas::TYPING_ATTR.as_str()));
    if typing.as_deref() == Some("false") {
        return false;
    }
    // A content pipe types no chord that holds the platform modifier, so such
    // a chord is the page's. A page is typed text whenever it has a caret,
    // and a chrome field, which carries no such attribute, keeps its chords.
    if typing.is_some() && (event.ctrl_key() || event.meta_key()) {
        return false;
    }
    let tag = target
        .dyn_ref::<web_sys::Element>()
        .map(|el| el.tag_name())
        .unwrap_or_default();
    let host = ambre_toile::ui::palette::Host::content_editable_if(
        target
            .dyn_ref::<web_sys::HtmlElement>()
            .is_some_and(|el| el.is_content_editable()),
    );
    ambre_toile::ui::palette::is_editable_tag(&tag, host)
}

/// Install the global command-keybinding listener (the keymap's DOM half).
/// This listener owns a `keydown` whose chord resolves in the keymap. The
/// booted application's handler says what the chord does, and whether a text
/// field keeps it (`ARCH-018`). Unmatched keys fall through to the canvas
/// listener (content navigation), so this never steals arrow keys.
pub(crate) fn install_command_keys(keymap: Keymap, commands: shell::CommandPath) {
    let palette = commands.palette_open;
    let listeners = listen_chords(keymap, palette, move |id, target, event| {
        if commands.key(id, target) {
            event.prevent_default();
        }
    });
    // The page keeps the two listeners for its whole life.
    std::mem::forget(listeners);
}

/// The two listeners of the keymap on the document, removed when dropped.
pub(crate) struct ChordListeners {
    document: web_sys::Document,
    keydown: Closure<dyn FnMut(web_sys::KeyboardEvent)>,
    pointerdown: Closure<dyn FnMut(web_sys::PointerEvent)>,
}

impl Drop for ChordListeners {
    fn drop(&mut self) {
        let _ = self
            .document
            .remove_event_listener_with_callback("keydown", self.keydown.as_ref().unchecked_ref());
        let _ = self.document.remove_event_listener_with_callback_and_bool(
            "pointerdown",
            self.pointerdown.as_ref().unchecked_ref(),
            true,
        );
    }
}

/// Read each key press of the document through `keymap`. Each command it
/// runs goes to `on_key` with the event. `on_key` cancels the default of
/// the event when it takes the key from the browser.
///
/// The listener holds the first step of a two-step chord until the next
/// chord (`UI-THREAD-073` to `UI-THREAD-075`). A pointer press anywhere
/// disarms it, so a key typed after a click is never a second step. No timer
/// runs (`UI-THREAD-077`). A second step closes the palette before its
/// command runs, as a row of the palette does: the first step may have
/// opened it (`CHROME-575`).
pub(crate) fn listen_chords(
    keymap: Keymap,
    palette: RwSignal<ambre_chrome::Openness>,
    on_key: impl Fn(StaticKey<Commands>, ambre_chrome::KeyTarget, &web_sys::KeyboardEvent) + 'static,
) -> Option<ChordListeners> {
    let document = web_sys::window()?.document()?;
    let armed = std::rc::Rc::new(std::cell::Cell::new(ambre_chrome::commands::Armed::Idle));
    let held = armed.clone();
    let keydown =
        Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |event: web_sys::KeyboardEvent| {
            // A modifier pressed alone is no chord, and keeps the step armed.
            let Some(chord) = ambre_chrome::keybinding_from_event(&event) else {
                return;
            };
            let press = keymap.read(held.get(), chord);
            held.set(press.armed);
            let id = match press.runs {
                ambre_chrome::commands::Runs::Nothing => return,
                ambre_chrome::commands::Runs::Chord(id) => id,
                ambre_chrome::commands::Runs::SecondStep(id) => {
                    palette.set(ambre_chrome::Openness::Closed);
                    id
                }
            };
            // A field the user types into (the editor's hidden input, a chrome
            // text field) may keep the key: the handler decides which.
            let target = if target_is_editable(&event) {
                ambre_chrome::KeyTarget::TextField
            } else {
                ambre_chrome::KeyTarget::Canvas
            };
            on_key(id, target, &event);
        });
    let pointerdown = Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |_| {
        armed.set(ambre_chrome::commands::Armed::Idle);
    });
    document
        .add_event_listener_with_callback("keydown", keydown.as_ref().unchecked_ref())
        .ok()?;
    // In the capture phase, so a control that stops the press still disarms.
    document
        .add_event_listener_with_callback_and_bool(
            "pointerdown",
            pointerdown.as_ref().unchecked_ref(),
            true,
        )
        .ok()?;
    Some(ChordListeners {
        document,
        keydown,
        pointerdown,
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;
