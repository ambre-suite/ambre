//! The download of a file the Logic thread wrote, handed to the browser.

/// Hand a file the Logic thread wrote to the browser as a download, typed with
/// its media type (`PROSE-IO-056`). A browser that refuses is logged: the
/// document itself is untouched either way.
pub(super) fn download(
    filename: &ambre_client_core::ExportFilename,
    media_type: &ambre_bus::MediaType,
    data: &ambre_core::Payload<ambre_client_core::FileBytes>,
) {
    use wasm_bindgen::JsCast;
    let parts = js_sys::Array::new();
    parts.push(&js_sys::Uint8Array::from(data.as_bytes()).buffer());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(media_type.as_str());
    let url = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .and_then(|blob| web_sys::Url::create_object_url_with_blob(&blob));
    let url = match url {
        Ok(url) => url,
        Err(e) => {
            tracing::warn!("Prose: the download could not start: {e:?}");
            return;
        }
    };
    let anchor = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.create_element("a").ok())
        .and_then(|e| e.dyn_into::<web_sys::HtmlAnchorElement>().ok());
    if let Some(anchor) = anchor {
        anchor.set_href(&url);
        anchor.set_download(filename.as_str());
        anchor.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}
