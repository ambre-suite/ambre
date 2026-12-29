//! The files dropped on the page of a text document. The shell reads them, and
//! Prose says what each becomes (`ARCH-018`).

use ambre_chrome::Writing;
use ambre_client_core::FileBytes;
use ambre_core::{Css, Payload, Point, Px, View};
use ambre_prose::chrome::{self, DroppedFiles, ProseSignals};
use ambre_prose::ui::file_drag::FileDrag;
use leptos::prelude::*;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;

use super::CommandPath;
use super::file_drop::files_dragged;
use crate::platform::{file_bytes, files_of};

/// Take the files dropped on the page (`PROSE-UI-601`, `PROSE-IO-193`). The
/// document hears the drag, for the controls lie over the canvas.
pub(super) fn install_page_file_drop(commands: CommandPath, prose: ProseSignals) {
    let cb = Closure::<dyn FnMut(web_sys::DragEvent)>::new(move |e: web_sys::DragEvent| {
        let step = |step| prose.file_drag.update(|steps| steps.push(step));
        let Some(data) = files_dragged(&e) else {
            return;
        };
        if e.type_() == "dragleave" {
            if page_under(e.related_target()).is_none() {
                step(FileDrag::Left);
            }
            return;
        }
        if page_under(e.target()).is_none() {
            return;
        }
        e.prevent_default();
        let at = on_canvas(&e, prose.canvas_origin.get_untracked());
        if e.type_() == "dragover" {
            data.set_drop_effect("copy");
            if chrome::dragged_picture(&data).is_some()
                && commands.access.writing() == Writing::Allowed
            {
                step(FileDrag::Over(at));
            }
            return;
        }
        step(FileDrag::Left);
        // A reader reads why nothing lands (`PROSE-UI-600`).
        if commands.refuses(chrome::drop_command()) {
            return;
        }
        let DroppedFiles { pictures, document } =
            DroppedFiles::sort(files_of(data.files()), commands.toasts);
        if let Some((id, file)) = document {
            commands.give_file(id, &file);
        }
        if !pictures.is_empty() {
            step(FileDrag::Over(at));
            read_pictures(pictures, prose, commands.toasts);
        }
    });
    let document = document();
    for kind in ["dragover", "dragleave", "drop"] {
        let _ = document.add_event_listener_with_callback(kind, cb.as_ref().unchecked_ref());
    }
    cb.forget();
}

/// Read each picture of a drop, then hand them to the view together.
fn read_pictures(files: Vec<web_sys::File>, prose: ProseSignals, toasts: ambre_chrome::Toasts) {
    wasm_bindgen_futures::spawn_local(async move {
        let read = picture_files(&files, toasts).await;
        let step = if read.is_empty() {
            FileDrag::Left
        } else {
            FileDrag::Pictures(read)
        };
        prose.file_drag.update(|steps| steps.push(step));
    });
}

/// The bytes of each picture of a drop. One the browser cannot read is left
/// out, and the user hears of it.
pub(super) async fn picture_files(
    files: &[web_sys::File],
    toasts: ambre_chrome::Toasts,
) -> Vec<Payload<FileBytes>> {
    let mut read = Vec::with_capacity(files.len());
    for file in files {
        match file_bytes(file).await {
            Some(data) => read.push(data),
            None => toasts.raise_once(
                ambre_chrome::ToastKind::Warning,
                ambre_chrome::commands::tr!("Could not read the picture"),
            ),
        }
    }
    read
}

/// The region of the document `target` lies in, `None` over a bar or a panel.
pub(super) fn page_under(target: Option<web_sys::EventTarget>) -> Option<web_sys::Element> {
    let target = target?.dyn_into::<web_sys::Element>().ok()?;
    target.closest(".ambre-content").ok().flatten()
}

/// The point of the canvas under the pointer. A canvas pixel is a CSS pixel in
/// size (`CANVAS-032`).
pub(super) fn on_canvas(e: &web_sys::DragEvent, origin: Point<Px<Css>>) -> Point<Px<View>> {
    Point::new(
        Px::<View>::new(e.client_x() as f32 - origin.x.get()),
        Px::<View>::new(e.client_y() as f32 - origin.y.get()),
    )
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "prose_file_drop_tests.rs"]
mod tests;
