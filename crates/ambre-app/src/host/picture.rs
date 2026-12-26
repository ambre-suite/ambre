//! The pictures a paste reads beside its text and its HTML
//! (`ambre-spec-clipboard.md`): a screenshot, and the files a Word copy names
//! on the disk.
//!
//! Each one crosses to the view inside the HTML of the paste, so no
//! application needs a format of its own for it.

use ambre_core::Payload;
use ambre_core::index::Len;
use wasm_bindgen::JsCast as _;

use super::clipboard::{CLIPBOARD_MAX_BYTES, ClipboardFormat, base64_encode};

/// The first picture file `data` pastes beside `text`, in a format the media
/// flow stores. A text of the user leaves none (`UI-THREAD-092`).
pub(super) fn file_of(data: &web_sys::DataTransfer, text: &str) -> Option<web_sys::Blob> {
    super::paste::pasted_files(data, text)
        .into_iter()
        .find(|file| matches!(file.type_().as_str(), "image/png" | "image/jpeg"))
        .map(web_sys::Blob::from)
}

/// A page that holds the picture `file` alone. A file past the clipboard bound
/// is cut one byte past it, so the reader refuses it by its size.
pub(crate) async fn page_of(file: &web_sys::Blob) -> Option<String> {
    let end = f64::from(CLIPBOARD_MAX_BYTES.get()) + 1.0;
    let part = file.slice_with_f64_and_f64(0.0, end).ok()?;
    let bytes = wasm_bindgen_futures::JsFuture::from(part.array_buffer())
        .await
        .ok()?;
    let bytes = js_sys::Uint8Array::new(bytes.unchecked_ref()).to_vec();
    let data = base64_encode(&Payload::new(bytes));
    Some(format!("<img src=\"data:;base64,{data}\">"))
}

/// `html` with the RTF of the same copy before it, when `html` names a file on
/// the disk, which no page may read. The RTF opens no tag: each `<` leaves it,
/// and no picture holds one.
pub(super) fn with_local_pictures(html: String, data: &web_sys::DataTransfer) -> String {
    if !html.contains("file:") {
        return html;
    }
    let mime = ClipboardFormat::Rtf.mime();
    match data.get_data(mime) {
        // Two digits spell one byte.
        Ok(rtf) if rtf.contains("\\pict") && Len::of(rtf.len() / 2) <= CLIPBOARD_MAX_BYTES => {
            let rtf = rtf.replace('<', "");
            format!("<script type=\"{mime}\">{rtf}</script>{html}")
        }
        _ => html,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;
