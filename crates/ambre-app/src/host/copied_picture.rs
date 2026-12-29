//! The copy whose picture is not drawn yet (`UI-THREAD-095`).
//!
//! A browser takes a clipboard write inside the gesture alone, and the pixels
//! come from another thread later. So the write starts at once over a promise
//! of the bytes, and the answer of the view settles that promise.

use ambre_bus::{CopyTicket, PictureStep};
use ambre_client_core::FileBytes;
use ambre_core::Payload;
use wasm_bindgen::prelude::*;

use super::clipboard::ClipboardFormat;

/// The two ends of the promise one clipboard item waits on.
struct Awaited {
    ticket: CopyTicket,
    resolve: js_sys::Function,
    reject: js_sys::Function,
}

impl Awaited {
    /// Hand the bytes over, or let the copy go.
    fn settle(self, picture: Option<&Payload<FileBytes>>) {
        let _ = match picture.and_then(png_blob) {
            Some(blob) => self.resolve.call1(&JsValue::UNDEFINED, &blob),
            None => self.reject.call0(&JsValue::UNDEFINED),
        };
    }
}

/// The picture the clipboard waits for. A new copy lets the one before it go.
#[derive(Default)]
pub(super) struct AwaitedPicture(Option<Awaited>);

impl AwaitedPicture {
    /// Take one step of a copy: open the clipboard, or settle what it waits on.
    pub(super) fn take(&mut self, step: PictureStep, notices: &ambre_canvas::NoticePublisher) {
        match step {
            PictureStep::Asked(ticket) => self.open(ticket, notices.clone()),
            PictureStep::Answered(ticket, picture) => self.settle(ticket, picture.as_ref()),
        }
    }

    /// Start the write of the copy of `ticket`, over bytes still to come.
    fn open(&mut self, ticket: CopyTicket, notices: ambre_canvas::NoticePublisher) {
        let refused = || refuse(&notices);
        // A page outside a secure context has no clipboard at all.
        let Some(clipboard) = crate::platform::async_clipboard() else {
            return refused();
        };
        let mut ends = None;
        let bytes = js_sys::Promise::new(&mut |resolve, reject| ends = Some((resolve, reject)));
        let Some(((resolve, reject), item)) = ends.zip(picture_item(&bytes)) else {
            return refused();
        };
        let awaited = Awaited {
            ticket,
            resolve,
            reject,
        };
        if let Some(before) = self.0.replace(awaited) {
            before.settle(None);
        }
        let write = clipboard.write(&js_sys::Array::of1(&item));
        wasm_bindgen_futures::spawn_local(async move {
            let written = wasm_bindgen_futures::JsFuture::from(write).await;
            // Bytes that never came have their own message, from the view.
            let drawn = wasm_bindgen_futures::JsFuture::from(bytes).await;
            match (written, drawn) {
                (Ok(_), _) => notices.publish(ambre_chrome::commands::tr!("Picture copied")),
                (Err(_), Ok(_)) => refuse(&notices),
                (Err(_), Err(_)) => {}
            }
        });
    }

    /// Settle the copy of `ticket`, when it is the last one asked.
    fn settle(&mut self, ticket: CopyTicket, picture: Option<&Payload<FileBytes>>) {
        if let Some(awaited) = self.0.take_if(|awaited| awaited.ticket == ticket) {
            awaited.settle(picture);
        }
    }
}

/// Say that the browser kept the clipboard shut.
fn refuse(notices: &ambre_canvas::NoticePublisher) {
    notices.publish(ambre_chrome::commands::tr!(
        "The browser gave no access to the clipboard, so the picture was not copied."
    ));
}

/// The item of a PNG whose bytes are `bytes`, or `None` where the browser
/// takes none.
fn picture_item(bytes: &js_sys::Promise) -> Option<web_sys::ClipboardItem> {
    let record = js_sys::Object::new();
    let kind = JsValue::from_str(ClipboardFormat::Png.mime());
    js_sys::Reflect::set(&record, &kind, bytes).ok()?;
    web_sys::ClipboardItem::new_with_record_from_str_to_blob_promise(&record).ok()
}

fn png_blob(picture: &Payload<FileBytes>) -> Option<web_sys::Blob> {
    let bytes = js_sys::Uint8Array::from(picture.as_bytes());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(ClipboardFormat::Png.mime());
    let parts = js_sys::Array::of1(&bytes);
    web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options).ok()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "copied_picture_tests.rs"]
mod tests;
