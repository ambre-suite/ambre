//! A file picker the page never mounts, and the asynchronous reads of the
//! clipboard. A paste routes through the same ladder as the native event.

use super::*;

/// Open a transient file picker and hand the chosen file's bytes to `on_bytes`,
/// read off the main thread (`File::array_buffer`). An application asks for
/// it through its handler, and names what it reads (`ARCH-018`).
///
/// The picker element never reaches the DOM. The code leaks the change
/// closure, because the picker is one-shot and lives only until the user picks
/// a file.
pub(crate) fn open_file_picker(
    accept: ambre_chrome::FileAccept,
    unreadable: &'static str,
    toasts: Toasts,
    on_bytes: impl Fn(ambre_core::Payload<ambre_client_core::FileBytes>) + Clone + 'static,
) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(input) = document
        .create_element("input")
        .ok()
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
    else {
        return;
    };
    input.set_type("file");
    let _ = input.set_attribute("accept", accept.as_attr());

    let picker = input.clone();
    let onchange = Closure::<dyn FnMut()>::new(move || {
        let Some(file) = picker.files().and_then(|fs| fs.get(0)) else {
            return;
        };
        let on_bytes = on_bytes.clone();
        wasm_bindgen_futures::spawn_local(async move {
            match file_bytes(&file).await {
                Some(data) => on_bytes(data),
                None => toasts.warning(unreadable),
            }
        });
    });
    input.set_onchange(Some(onchange.as_ref().unchecked_ref()));
    onchange.forget();
    input.click();
}

/// The bytes of a file the user picked or dropped, `None` when the browser
/// could not read it.
pub(crate) async fn file_bytes(
    file: &web_sys::File,
) -> Option<ambre_core::Payload<ambre_client_core::FileBytes>> {
    let buf = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await;
    Some(ambre_core::Payload::new(
        js_sys::Uint8Array::new(&buf.ok()?).to_vec(),
    ))
}

/// Service the toolbar/menu Paste button by reading the OS clipboard with the
/// async Clipboard API. `read()` recovers the private Ambre payload, the
/// ownership token and the plain text; the click handler started `read_promise`
/// synchronously, so the read keeps the gesture. On a browser without `read()`
/// it falls back to `readText()`. The host routes the decoded transport to the
/// active view through the same ladder as the native `paste` event
/// (`UI-THREAD-024`). Best-effort: a clipboard the browser will not surface
/// (permission denied, unsupported) earns a log line, not a failure -- Ctrl+V
/// still works. A `Plain` form keeps the text alone, for the paste-as-plain-text
/// entry (`PROSE-UI-227`).
///
/// Any other form travels with the blob, and the view
/// reads the part it names.
pub(crate) async fn paste_from_clipboard(
    read_promise: js_sys::Promise,
    clipboard: web_sys::Clipboard,
    paste_tx: ambre_bus::conduit::Sender<host::ClipboardPaste>,
    toasts: Toasts,
    form: PasteForm,
) {
    let (mut blob, mut token, mut found) = match read_clipboard_blob(read_promise).await {
        Some((blob, token)) => (blob, token, true),
        None => (ambre_bus::ClipboardBlob::default(), None, false),
    };

    // Fallback for browsers without structured `read()`.
    if !found
        && let Ok(val) = wasm_bindgen_futures::JsFuture::from(clipboard.read_text()).await
        && let Some(text) = val.as_string().filter(|t| !t.is_empty())
    {
        blob.text = text;
        found = true;
    }

    if !found {
        tracing::warn!("clipboard read unavailable for the Paste button (use Ctrl+V)");
        toasts.warning(ambre_chrome::commands::tr!(
            "Could not read the clipboard; use Ctrl+V to paste"
        ));
        return;
    }

    if form == PasteForm::Plain {
        blob = ambre_bus::ClipboardBlob {
            text: blob.text,
            form: PasteForm::Plain,
            ..ambre_bus::ClipboardBlob::default()
        };
        token = None;
    }
    blob.form = form;

    // The host compares the token and pastes through the active view
    // (`UI-THREAD-024`, `UI-THREAD-025`).
    let _ = paste_tx.try_send(host::ClipboardPaste { blob, token });
}

/// The asynchronous clipboard, or `None` where it is undefined: outside a
/// secure context, such as http:// on a LAN IP.
pub(crate) fn async_clipboard() -> Option<web_sys::Clipboard> {
    let clipboard = web_sys::window()?.navigator().clipboard();
    let v: &wasm_bindgen::JsValue = clipboard.as_ref();
    (!v.is_undefined() && !v.is_null()).then_some(clipboard)
}

/// Decode a structured `read()`: the private bytes, the ownership token, the
/// HTML and the plain text, in whatever order the browser lists them. `None`
/// when the read was refused or surfaced nothing.
pub(crate) async fn read_clipboard_blob(
    read_promise: js_sys::Promise,
) -> Option<(ambre_bus::ClipboardBlob, Option<ambre_bus::ClipToken>)> {
    let mut blob = ambre_bus::ClipboardBlob::default();
    let mut token: Option<ambre_bus::ClipToken> = None;
    let mut found = false;
    let mut picture = None;
    let val = wasm_bindgen_futures::JsFuture::from(read_promise)
        .await
        .ok()?;
    let items = val.dyn_into::<js_sys::Array>().ok()?;
    for item in items.iter() {
        let Ok(item) = item.dyn_into::<web_sys::ClipboardItem>() else {
            continue;
        };
        let types = item.types();
        let has = |format: host::ClipboardFormat| {
            types
                .iter()
                .any(|v| v.as_string().as_deref() == Some(format.mime()))
        };
        if has(host::ClipboardFormat::WebAmbre)
            && let Some(b64) = read_clipboard_item(&item, host::ClipboardFormat::WebAmbre).await
        {
            blob.ambre = host::base64_decode(&b64);
            found = true;
        }
        if has(host::ClipboardFormat::WebAmbreToken)
            && let Some(t) = read_clipboard_item(&item, host::ClipboardFormat::WebAmbreToken).await
        {
            token = ambre_bus::ClipToken::new(t);
            found = true;
        }
        if has(host::ClipboardFormat::Html)
            && let Some(html) = read_clipboard_item(&item, host::ClipboardFormat::Html).await
        {
            blob.html = Some(html).filter(|h| !h.is_empty());
            found = true;
        }
        if has(host::ClipboardFormat::PlainText)
            && let Some(text) = read_clipboard_item(&item, host::ClipboardFormat::PlainText).await
        {
            blob.text = text;
            found = true;
        }
        if has(host::ClipboardFormat::Png) {
            picture = Some(item);
        }
    }
    // A browser that refused the `web ` types left the token in the HTML
    // (`UI-THREAD-057`).
    let token = token.or_else(|| {
        blob.html
            .as_deref()
            .and_then(ambre_bus::ClipboardBlob::html_token)
    });
    // A picture with no text beside it pastes as a page that holds it
    // (`UI-THREAD-090`).
    if blob.ambre.is_none()
        && token.is_none()
        && blob.text.trim().is_empty()
        && let Some(item) = picture
        && let Ok(file) =
            wasm_bindgen_futures::JsFuture::from(item.get_type(host::ClipboardFormat::Png.mime()))
                .await
        && let Ok(file) = file.dyn_into::<web_sys::Blob>()
        && let Some(html) = host::picture::page_of(&file).await
    {
        blob.html = Some(html);
        found = true;
    }
    found.then_some((blob, token))
}

/// Read one type of a [`web_sys::ClipboardItem`] as a string (its blob
/// decoded as UTF-8). `None` on any failure.
pub(crate) async fn read_clipboard_item(
    item: &web_sys::ClipboardItem,
    format: host::ClipboardFormat,
) -> Option<String> {
    let blob_val = wasm_bindgen_futures::JsFuture::from(item.get_type(format.mime()))
        .await
        .ok()?;
    let blob = blob_val.dyn_into::<web_sys::Blob>().ok()?;
    let text_val = wasm_bindgen_futures::JsFuture::from(blob.text())
        .await
        .ok()?;
    text_val.as_string()
}
