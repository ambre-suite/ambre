//! The pictures dropped on a sheet. The shell reads them, and the view stands
//! them under the pointer.

use ambre_chrome::FileAccept;
use ambre_trame::ui::DroppedPictures;
use ambre_trame::ui::commands::INSERT_PICTURE;
use leptos::prelude::*;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;

use super::CommandPath;
use super::file_drop::files_dragged;
use super::prose_file_drop::{on_canvas, page_under, picture_files};
use crate::platform::files_of;

/// Take the pictures dropped on the grid. The document hears the drag, for the
/// controls lie over the canvas.
pub(super) fn install_sheet_file_drop(
    commands: CommandPath,
    dropped: RwSignal<Option<DroppedPictures>>,
) {
    let cb = Closure::<dyn FnMut(web_sys::DragEvent)>::new(move |e: web_sys::DragEvent| {
        let Some(data) = files_dragged(&e) else {
            return;
        };
        if page_under(e.target()).is_none() {
            return;
        }
        e.prevent_default();
        if e.type_() == "dragover" {
            data.set_drop_effect("copy");
            return;
        }
        // A reader reads why nothing lands.
        if commands.refuses(INSERT_PICTURE) {
            return;
        }
        let at = on_canvas(&e, crate::host::canvas_origin());
        let (pictures, others): (Vec<_>, Vec<_>) =
            files_of(data.files()).into_iter().partition(is_picture);
        let toasts = commands.toasts;
        if !others.is_empty() {
            toasts.warning(ambre_chrome::commands::tr!(
                "A sheet takes PNG or JPEG pictures. Use Import for a workbook."
            ));
        }
        if pictures.is_empty() {
            return;
        }
        wasm_bindgen_futures::spawn_local(async move {
            let files = picture_files(&pictures, toasts).await;
            if !files.is_empty() {
                dropped.set(Some(DroppedPictures { at, files }));
            }
        });
    });
    let document = document();
    for kind in ["dragover", "drop"] {
        let _ = document.add_event_listener_with_callback(kind, cb.as_ref().unchecked_ref());
    }
    cb.forget();
}

/// Whether the picker of a picture offers `file`, by its media type or by its
/// name. A file manager may name no media type.
fn is_picture(file: &web_sys::File) -> bool {
    let name = file.name().to_lowercase();
    let mut offers = FileAccept::Picture.as_attr().split(',');
    offers.any(|offer| offer == file.type_() || (offer.starts_with('.') && name.ends_with(offer)))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "trame_file_drop_tests.rs"]
mod tests;
