//! The files a user gives a message composer: a drop on a region, a paste, or
//! the attach control. Each takes one path.

use super::*;

/// Attach the file drop to a Murmure page. A file dropped on the content
/// region joins the draft of the channel, and one dropped on the panel of a
/// thread that thread's. The document hears the drop: the panel mounts later,
/// and the controls lie over the canvas.
pub(crate) fn install_murmure_file_drop(relay: ambre_murmure::chrome::MurmureRelay) {
    let document = leptos::prelude::document();
    for kind in ["dragover", "drop"] {
        let cb = Closure::<dyn FnMut(web_sys::DragEvent)>::new(move |e: web_sys::DragEvent| {
            let Some(data) = e.data_transfer() else {
                return;
            };
            // A text dragged into a field of the page keeps its default.
            if !crate::shell::file_drop::carries_files(&data) {
                return;
            }
            // Else the browser leaves the page for the file dropped.
            e.prevent_default();
            if kind == "drop"
                && let Some(region) = e.target().as_ref().and_then(region_under)
            {
                hand_files(relay, region, files_of(data.files()));
            }
        });
        let _ = document.add_event_listener_with_callback(kind, cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

/// The message region `target` lies in, `None` off both.
fn region_under(target: &web_sys::EventTarget) -> Option<ambre_murmure::Region> {
    let target = target.dyn_ref::<web_sys::Element>()?;
    let within = |selector: &str| target.closest(selector).ok().flatten().is_some();
    if within(".ambre-panel") {
        Some(ambre_murmure::Region::Thread)
    } else if within(".ambre-content") {
        Some(ambre_murmure::Region::Channel)
    } else {
        None
    }
}

/// The files of `list`, a drop, a paste or a pick, in its order.
pub(crate) fn files_of(list: Option<web_sys::FileList>) -> Vec<web_sys::File> {
    let mut files = Vec::new();
    if let Some(list) = list {
        for i in 0..list.length() {
            files.extend(list.get(i));
        }
    }
    files
}

/// Read `files` in order, and hand each to the draft the composer of `region`
/// shows now, whatever it shows once they are read. A drop, a paste and the
/// attach control of each composer share it (the Murmure attachments spec).
/// With no composer on screen, nothing is read.
pub(crate) fn hand_files(
    relay: ambre_murmure::chrome::MurmureRelay,
    region: ambre_murmure::Region,
    files: Vec<web_sys::File>,
) {
    use ambre_murmure::ui::uploads::{FILE_MAX, PickedFile, Unread};
    let Some(of) = relay.draft_of(region) else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        for file in files {
            let data = if file.size() > FILE_MAX.get() as f64 {
                Err(Unread::TooLarge)
            } else {
                wasm_bindgen_futures::JsFuture::from(file.array_buffer())
                    .await
                    .map(|buf| js_sys::Uint8Array::new(&buf).to_vec().into())
                    .map_err(|_| Unread::Refused)
            };
            relay.drop_file(
                of,
                PickedFile {
                    name: file.name(),
                    media_type: ambre_bus::MediaType::new(file.type_()),
                    data,
                },
            );
        }
    });
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "message_files_tests.rs"]
pub(crate) mod tests;
