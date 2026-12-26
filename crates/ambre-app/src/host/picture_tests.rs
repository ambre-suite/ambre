use super::*;
use wasm_bindgen_test::*;

fn file(kind: &str, bytes: &[u8]) -> web_sys::File {
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    let options = web_sys::FilePropertyBag::new();
    options.set_type(kind);
    web_sys::File::new_with_buffer_source_sequence_and_options(&parts, "picture", &options)
        .expect("a file")
}

/// `UI-THREAD-090`: the first picture of a format the media flow stores is
/// read, whatever the files before it hold.
#[wasm_bindgen_test]
async fn the_first_stored_picture_becomes_a_page() {
    let data = web_sys::DataTransfer::new().expect("a transfer");
    let items = data.items();
    assert!(file_of(crate::platform::files_of(data.files())).is_none());
    for (kind, bytes) in [("image/gif", [1u8, 2, 3]), ("image/png", [4, 5, 6])] {
        items
            .add_with_file(&file(kind, &bytes))
            .expect("the file is added");
    }
    let picture = file_of(crate::platform::files_of(data.files())).expect("a picture");
    assert_eq!(
        page_of(&picture).await.as_deref(),
        Some("<img src=\"data:;base64,BAUG\">")
    );
}

/// `UI-THREAD-091`: the RTF of a copy goes with an HTML that names a file on
/// the disk, and with no other. No text of it closes the element that holds
/// it.
#[wasm_bindgen_test]
fn the_rtf_goes_with_the_files_the_html_names() {
    let data = web_sys::DataTransfer::new().expect("a transfer");
    let remote = "<img src=\"https://a/b.png\">";
    let local = "<img src=\"file:///C:/b.png\">";
    let with = |html: &str| with_local_pictures(html.to_owned(), &data);
    assert_eq!(with(local), local, "no RTF");
    let rtf = r"{\rtf1 </script>{\pict\pngblip 00}}";
    data.set_data(ClipboardFormat::Rtf.mime(), rtf)
        .expect("set");
    assert_eq!(with(remote), remote);
    assert_eq!(
        with(local),
        format!(
            r#"<script type="text/rtf">{{\rtf1 /script>{{\pict\pngblip 00}}}}</script>{local}"#
        )
    );
}
