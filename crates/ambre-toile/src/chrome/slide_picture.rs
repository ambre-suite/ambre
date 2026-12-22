// ambre-toile/src/chrome/slide_picture.rs
// ============================================================================
// One picture of a slide (`TOILE-UI-495`): the PNG bytes the Logic thread drew,
// shown through an object URL. The Slides section, the presenter view and its
// strip share it. A blob URL serves the presenter's window too, since it shares
// the opener's origin. No second GPU surface draws a slide.
// ============================================================================

use crate::ui::deck::SlidePng;
use leptos::prelude::*;

/// The picture `png` reads, blank until one lands. Each new picture revokes
/// the URL of the last, and so does the picture's removal.
pub(crate) fn slide_picture(png: Signal<Option<SlidePng>>) -> impl IntoView {
    let src = RwSignal::new(None::<String>);
    // The URL to revoke, read by the cleanup when the signal may be gone.
    let held = StoredValue::new_local(None::<String>);
    Effect::new(move |_| {
        let next = png.get().and_then(|png| object_url(&png));
        held.update_value(|old| {
            if let Some(old) = old.take() {
                let _ = web_sys::Url::revoke_object_url(&old);
            }
            old.clone_from(&next);
        });
        src.set(next);
    });
    on_cleanup(move || {
        held.try_update_value(|old| {
            if let Some(old) = old.take() {
                let _ = web_sys::Url::revoke_object_url(&old);
            }
        });
    });
    move || {
        src.get().map(
            |src| view! { <img class="toile-slide-picture" src=src alt="" draggable="false" /> },
        )
    }
}

/// An object URL over the bytes of `png`, or `None` when the browser
/// refuses one.
fn object_url(png: &SlidePng) -> Option<String> {
    let array = js_sys::Uint8Array::from(png.bytes());
    let parts = js_sys::Array::new();
    parts.push(&array.buffer());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("image/png");
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options).ok()?;
    web_sys::Url::create_object_url_with_blob(&blob).ok()
}
