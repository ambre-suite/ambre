//! The clipboard types Ambre reads and writes, their base64 transport, and
//! the asynchronous publish that re-writes every type of a copy.

use ambre_bus::CopyTurn;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

use ambre_core::{ClipboardBytes, Payload};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

/// The clipboard types Ambre reads and writes, one variant each
/// (`ambre-spec-clipboard.md`). The browser takes a type as its MIME name,
/// which [`ClipboardFormat::mime`] spells at the DOM call alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ClipboardFormat {
    /// The `text/plain` mirror every program reads.
    PlainText,
    /// The `text/html` a view wrote for another editor.
    Html,
    /// Private type carrying the base64 postcard
    /// [`ClipboardPayload`](ambre_trame::message::ClipboardPayload) for an internal
    /// round-trip on the *synchronous* `copy`/`paste` events (Ctrl+C/Ctrl+V).
    /// Browsers that reject it fall back to `text/plain`.
    Ambre,
    /// Synchronous same-tab ownership marker (`UI-THREAD-007`). Written into
    /// the clipboard event's `DataTransfer` *synchronously* during
    /// `copy`/`cut`, it always reaches the OS clipboard. The async write that
    /// follows replaces it. The token then reads back from the HTML of that
    /// write (`UI-THREAD-057`). Chrome keeps it under the `web ` variant too,
    /// which a `paste` event cannot see.
    ///
    /// On `paste`, a value here equal to this page's token proves the
    /// clipboard still holds THIS tab's own last copy. The view then pastes
    /// the copy it kept in memory at full fidelity. Any foreign copy (another
    /// app / tab) overwrites the clipboard and drops the marker, so its
    /// absence correctly means "not ours".
    AmbreToken,
    /// [`Self::Ambre`] under the `web ` prefix the *asynchronous* Clipboard
    /// API (`navigator.clipboard.read`/`write`) requires for a custom type.
    /// This is the signal the toolbar/menu Paste button uses, since it cannot
    /// ride a native `paste` event.
    WebAmbre,
    /// [`Self::AmbreToken`] under the `web ` prefix. The async publish writes
    /// it beside the payload so the whole-clipboard `write` never removes the
    /// token the copy event established (`UI-THREAD-023`). The Paste button
    /// reads it back to answer rung 2 of the fidelity ladder.
    WebAmbreToken,
    /// The bytes of a picture: a screenshot read, or the picture of a chart
    /// written (`UI-THREAD-095`).
    Png,
    /// The RTF of a Word copy, which holds the pictures its HTML names on the
    /// disk. Read, never written.
    Rtf,
}

impl ClipboardFormat {
    /// The MIME name, for the call into the clipboard API.
    pub(crate) const fn mime(self) -> &'static str {
        match self {
            Self::PlainText => "text/plain",
            Self::Html => "text/html",
            Self::Ambre => "application/x-ambre",
            Self::AmbreToken => "application/x-ambre-token",
            Self::WebAmbre => "web application/x-ambre",
            Self::WebAmbreToken => "web application/x-ambre-token",
            Self::Png => "image/png",
            Self::Rtf => "text/rtf",
        }
    }
}

/// Base64-encode bytes for transport as a clipboard string (UTF-8 safe).
pub(crate) fn base64_encode(bytes: &Payload<ClipboardBytes>) -> String {
    BASE64.encode(bytes.as_bytes())
}

/// The most bytes a private payload decodes to (`UI-THREAD-081`,
/// `ambre-spec-budgets.md section 6`). Any page can write the private type,
/// and the bytes are decoded on the UI thread, then read again on the Logic
/// thread.
pub(crate) const CLIPBOARD_MAX_BYTES: ambre_core::index::Len<ambre_core::Byte> =
    ambre_core::index::Len::<ambre_core::Byte>::new(32 * 1024 * 1024);

/// Decode a base64 clipboard string back to bytes; `None` on malformed input,
/// and on a text that would decode past [`CLIPBOARD_MAX_BYTES`]. The length
/// is read before any decode, so a larger text allocates nothing.
pub(crate) fn base64_decode(s: &str) -> Option<Payload<ClipboardBytes>> {
    let decoded = ambre_core::index::Len::<ambre_core::Byte>::of(s.len() / 4 * 3);
    if decoded > CLIPBOARD_MAX_BYTES {
        return None;
    }
    BASE64.decode(s).ok().map(Payload::<ClipboardBytes>::new)
}

/// What this page knows of the system clipboard since its last write there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Claim {
    /// Something else was copied since, or may have been.
    #[default]
    Lost,
    /// The window is out of focus, where another program may copy.
    Away,
    /// Nothing was copied since: the clipboard holds the last copy published.
    Held,
}

/// Whether the clipboard still holds the last copy this page published
/// (`UI-THREAD-088`). A cell of its own, so the events that end the claim
/// never borrow the host.
#[derive(Clone, Debug, Default)]
pub(crate) struct ClipClaim(Rc<std::cell::Cell<Claim>>);

impl ClipClaim {
    /// End the claim at each `copy` or `cut` of the page, whatever element it
    /// is for, and while the window is out of focus.
    pub(crate) fn watch(&self, window: &web_sys::Window) {
        for (event, next) in [
            ("copy", Claim::Lost),
            ("cut", Claim::Lost),
            ("focus", Claim::Lost),
            ("blur", Claim::Away),
        ] {
            let claim = Rc::clone(&self.0);
            // The capture phase hears an event that its element stops. The
            // focus of an element passes here too, and says nothing.
            let page: web_sys::EventTarget = window.clone().into();
            let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| {
                let of_page = ev.target().is_some_and(|target| target == page);
                if matches!(event, "copy" | "cut") || of_page {
                    claim.set(next);
                }
            });
            let _ = window.add_event_listener_with_callback_and_bool(
                event,
                cb.as_ref().unchecked_ref(),
                true,
            );
            cb.forget();
        }
    }

    /// Something else goes to the clipboard than the copy of the page.
    pub(super) fn end(&self) {
        self.0.set(Claim::Lost);
    }

    /// Mirror `blob` to the system clipboard, under the token of its copy. An
    /// answer that completes a copy goes there only over that copy.
    pub(crate) fn mirror(
        &self,
        blob: ambre_bus::ClipboardBlob,
        turn: CopyTurn,
        token: ambre_bus::ClipToken,
    ) {
        match (turn, self.0.get()) {
            (CopyTurn::First, Claim::Away) | (CopyTurn::Completed, Claim::Held) => {}
            (CopyTurn::First, _) => self.0.set(Claim::Held),
            (CopyTurn::Completed, _) => return,
        }
        async_write_clipboard(blob, turn, token);
    }
}

/// Best-effort asynchronous publish of a copied range to the OS clipboard via
/// `navigator.clipboard.write`. It carries the tab-separated `text/plain`, the
/// `text/html` a view wrote for another editor, the private `web ` payload type
/// and the `web ` ownership token. The write replaces
/// the whole clipboard, so it re-publishes everything the copy event established
/// rather than dropping the token a frame after the copy (`UI-THREAD-023`).
/// Where the browser refuses the `web ` types, it writes the standard ones
/// alone (`UI-THREAD-055`).
///
/// Runs
/// in addition to the synchronous `setData`; a failure is ignored, and the
/// synchronous formats stay. A success replaces them. The token then reaches
/// the next `paste` event in the HTML alone (`UI-THREAD-057`).
fn async_write_clipboard(
    blob: ambre_bus::ClipboardBlob,
    turn: CopyTurn,
    token: ambre_bus::ClipToken,
) {
    let Some(clipboard) = web_sys::window().map(|w| w.navigator().clipboard()) else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        let write = |item: web_sys::ClipboardItem| {
            wasm_bindgen_futures::JsFuture::from(clipboard.write(&js_sys::Array::of1(&item)))
        };
        let _ = publish(&blob, turn, &token, clipboard_item, write).await;
    });
}

/// Writes the item of [`publish_item`] through `write`, and answers which item
/// landed, or `None` when no write landed.
///
/// Firefox 156 refuses the `web ` types in the item constructor. Firefox 153
/// ESR builds the item, and refuses those types at the write. So a refused
/// write of the `web ` types writes the item without them once more. The
/// second write runs inside the same user activation (`UI-THREAD-055`).
///
/// An answer that completes a copy adds private bytes alone. So it is never
/// written without them: that would take the first answer's away
/// (`UI-THREAD-089`).
pub(super) async fn publish<T, W>(
    blob: &ambre_bus::ClipboardBlob,
    turn: CopyTurn,
    token: &ambre_bus::ClipToken,
    build: impl Fn(&[(ClipboardFormat, Option<&str>)]) -> Option<T>,
    write: impl Fn(T) -> W,
) -> Option<WebTypes>
where
    W: std::future::Future<Output = Result<JsValue, JsValue>>,
{
    let Published { item, web } = publish_item(blob, token, &build)?;
    if turn == CopyTurn::Completed && web == WebTypes::Dropped {
        return None;
    }
    if write(item).await.is_ok() {
        return Some(web);
    }
    if web == WebTypes::Dropped || turn == CopyTurn::Completed {
        return None;
    }
    let item = dropped_item(blob, token, &build)?;
    write(item).await.ok().map(|_| WebTypes::Dropped)
}

/// Whether a published clipboard item carries the `web ` types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WebTypes {
    /// The browser refused them: the item holds the text and the marked HTML.
    Dropped,
    /// The item holds the private bytes and the token beside the text.
    Carried,
}

/// The item an asynchronous clipboard write publishes.
#[derive(Debug)]
pub(super) struct Published<T> {
    pub(super) item: T,
    pub(super) web: WebTypes,
}

/// The item the asynchronous write publishes, and whether it carries the `web `
/// types. `build` makes an item from `(type, value)` pairs, or refuses it. The
/// private bytes travel as base64, a clipboard string.
///
/// The first attempt carries the mirror, the HTML, the prefixed private bytes
/// and the prefixed token (`UI-THREAD-006`, `UI-THREAD-023`). Firefox rejects
/// the `web ` types in the item constructor (throwaway Firefox 156 run). The copy
/// event left only the token, so without a second attempt no other application
/// could paste the copy.
///
/// Both carry the token in an HTML comment as well. A `paste` event sees no
/// `web ` type, so the comment alone tells it at once whose copy it holds
/// (`UI-THREAD-057`). A view that wrote no HTML gets the comment by itself.
pub(super) fn publish_item<T>(
    blob: &ambre_bus::ClipboardBlob,
    token: &ambre_bus::ClipToken,
    build: impl Fn(&[(ClipboardFormat, Option<&str>)]) -> Option<T>,
) -> Option<Published<T>> {
    let html = blob.html.as_deref().unwrap_or_default();
    let html = ambre_bus::ClipboardBlob::mark_html(html, token);
    let payload = blob.ambre.as_ref().map(base64_encode);
    let full = [
        (ClipboardFormat::PlainText, Some(blob.text.as_str())),
        (ClipboardFormat::Html, Some(html.as_str())),
        (ClipboardFormat::WebAmbre, payload.as_deref()),
        (ClipboardFormat::WebAmbreToken, Some(token.as_str())),
    ];
    if let Some(item) = build(&full) {
        return Some(Published {
            item,
            web: WebTypes::Carried,
        });
    }
    dropped_item(blob, token, build).map(|item| Published {
        item,
        web: WebTypes::Dropped,
    })
}

/// The item without the `web ` types: the mirror and the marked HTML
/// (`UI-THREAD-055`, `UI-THREAD-057`).
fn dropped_item<T>(
    blob: &ambre_bus::ClipboardBlob,
    token: &ambre_bus::ClipToken,
    build: impl Fn(&[(ClipboardFormat, Option<&str>)]) -> Option<T>,
) -> Option<T> {
    let html = blob.html.as_deref().unwrap_or_default();
    let html = ambre_bus::ClipboardBlob::mark_html(html, token);
    build(&[
        (ClipboardFormat::PlainText, Some(blob.text.as_str())),
        (ClipboardFormat::Html, Some(html.as_str())),
    ])
}

/// Build a ClipboardItem from `(type, value)` pairs, skipping absent values.
/// `None` when the browser refuses one of the types.
pub(super) fn clipboard_item(
    entries: &[(ClipboardFormat, Option<&str>)],
) -> Option<web_sys::ClipboardItem> {
    let record = js_sys::Object::new();
    for (kind, value) in entries {
        if let Some(value) = value {
            let promise = js_sys::Promise::resolve(&JsValue::from_str(value));
            js_sys::Reflect::set(&record, &JsValue::from_str(kind.mime()), &promise).ok()?;
        }
    }
    web_sys::ClipboardItem::new_with_record_from_str_to_str_promise(&record).ok()
}

/// The decoded result of an async clipboard read. The shell sends it to the
/// host, which routes it to the active view through the same ladder as the
/// native `paste` event (`UI-THREAD-024`). `token` is the ownership marker
/// read back; the host compares it against this page's token to answer rung 2
/// (`UI-THREAD-007`). The host names no application: it addresses the active
/// view (`UI-THREAD-025`).
pub(crate) struct ClipboardPaste {
    pub(crate) blob: ambre_bus::ClipboardBlob,
    pub(crate) token: Option<ambre_bus::ClipToken>,
}
