use super::super::page::el;
use super::super::prose_page::Page;
use ambre_bus::RestEvent;
use ambre_bus::interop::InteropRequest;
use ambre_prose::message::{BlockId, ImportFormat, MediaRequest, ProseCommand};
use wasm_bindgen_test::wasm_bindgen_test;

/// A picture of four pixels by four.
const SQUARE: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x08, 0x02, 0x00, 0x00, 0x00, 0x26, 0x93, 0x09,
    0x29, 0x00, 0x00, 0x00, 0x10, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x50, 0x48, 0x58, 0x00,
    0x47, 0x0c, 0xc4, 0x71, 0x00, 0xcc, 0x43, 0x12, 0x01, 0xb0, 0xb4, 0x9c, 0xd7, 0x00, 0x00, 0x00,
    0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Two paragraphs after the empty one a document opens on.
async fn page() -> (Page, Vec<BlockId>) {
    let page = Page::with(&["one", "two"]).await;
    let blocks = page.state.root_blocks();
    (page, blocks)
}

/// A transfer of files, each with its name, its media type and its bytes.
fn files(of: &[(&str, &str, &[u8])]) -> web_sys::DataTransfer {
    let data = web_sys::DataTransfer::new().unwrap();
    for (name, media_type, bytes) in of {
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(*bytes));
        let options = web_sys::FilePropertyBag::new();
        options.set_type(media_type);
        let file =
            web_sys::File::new_with_u8_array_sequence_and_options(&parts, name, &options).unwrap();
        data.items().add_with_file(&file).unwrap();
    }
    data
}

/// Raise the drag event `kind` on the canvas, the pointer `below` its top.
/// Answers whether the page took it.
fn drag_at(kind: &str, below: f32, data: &web_sys::DataTransfer) -> bool {
    let canvas = el(".ambre-canvas");
    let rect = canvas.get_bounding_client_rect();
    let init = web_sys::DragEventInit::new();
    init.set_data_transfer(Some(data));
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_client_x(rect.left() as i32 + 300);
    init.set_client_y((rect.top() as f32 + below) as i32);
    let ev = web_sys::DragEvent::new_with_event_init_dict(kind, &init).unwrap();
    canvas.dispatch_event(&ev).unwrap();
    ev.default_prevented()
}

/// Whether the page shows the line of a dragged picture.
fn line(page: &Page) -> bool {
    page.view(|view| view.state().dragged_place().is_some())
}

/// Store each picture the document asks to store, the last one first, and
/// answer how many there were.
fn store(page: &mut Page) -> usize {
    let mut asked = page.state.take_media_requests();
    asked.retain(|request| matches!(request, MediaRequest::Upload { .. }));
    for (request, digit) in asked.iter().rev().zip(["b", "a"]) {
        let MediaRequest::Upload { id, .. } = request else {
            continue;
        };
        let address = digit.repeat(64);
        let _ = page.state.handle_media_event(
            *id,
            RestEvent::MediaUploaded {
                document_id: page.id,
                content_hash: ambre_core::Validated::parse(address).unwrap(),
            },
        );
    }
    asked.len()
}

/// `PROSE-UI-599`, `PROSE-UI-601`: the pictures dropped between two paragraphs land there,
/// in the order of the files, and the caret stays. A picture asks nothing.
#[wasm_bindgen_test]
async fn pictures_dropped_on_the_page_land_under_the_pointer() {
    let (mut page, blocks) = page().await;
    // The lowest point of the first paragraph.
    let below = page.point_of(blocks[1], 0).y.get();
    let data = files(&[("a.png", "image/png", SQUARE), ("b.PNG", "", SQUARE)]);
    assert!(drag_at("dragover", below, &data));
    page.settle().await;
    assert!(line(&page), "the line shows");
    assert!(drag_at("drop", below, &data));
    page.settle_later().await;
    assert!(!line(&page));
    assert_eq!(store(&mut page), 2);
    let after = page.state.root_blocks();
    assert_eq!(after.len(), 5);
    assert_eq!(
        (after[0], after[1], after[4]),
        (blocks[0], blocks[1], blocks[2])
    );
    assert_eq!(page.count(".ambre-toast"), 0);
}

/// `PROSE-IO-193`: a document dropped on the page sends the import that the
/// menu sends for the same file.
#[wasm_bindgen_test]
async fn a_document_dropped_on_the_page_is_imported_as_from_the_menu() {
    let (mut page, _) = page().await;
    let html: &[u8] = b"<!doctype html><p>three</p>";
    for (name, bytes, format) in [
        ("notes.md", b"# three".as_slice(), ImportFormat::Markdown),
        ("page.html", html, ImportFormat::Html),
    ] {
        page.sent.clear();
        assert!(drag_at("drop", 100.0, &files(&[(name, "", bytes)])));
        page.settle_later().await;
        let [ProseCommand::Interop(InteropRequest::Import(import))] = &page.sent[..] else {
            panic!("one import: {:?}", page.sent);
        };
        assert_eq!(import.format, format);
        assert_eq!(import.data.as_bytes(), bytes);
    }
}

/// `PROSE-UI-600`: a reader drops nothing and reads why. A file of another
/// kind, and two documents at once, change nothing and get one message. A
/// picture beside them still lands.
#[wasm_bindgen_test]
async fn a_drop_the_page_cannot_take_says_why() {
    let film: (&str, &str, &[u8]) = ("film.mov", "video/quicktime", b"abc");
    let note: (&str, &str, &[u8]) = ("a.md", "", b"a");
    for (dropped, pictures) in [
        (vec![film, film], 0),
        (vec![note, note], 0),
        (vec![film, ("a.png", "image/png", SQUARE)], 1),
    ] {
        let (mut page, _) = page().await;
        assert!(drag_at("drop", 100.0, &files(&dropped)));
        page.settle_later().await;
        assert_eq!(page.sent.len(), pictures, "{:?}", page.sent);
        let told = page.texts(".ambre-toast");
        assert_eq!(told.len(), 1, "one message: {told:?}");
        assert!(told[0].contains("at a time"), "{told:?}");
    }

    let (mut page, _) = page().await;
    page.give_role(ambre_bus::Role::Viewer).await;
    let data = files(&[("a.png", "image/png", SQUARE)]);
    assert!(
        drag_at("dragover", 100.0, &data),
        "the browser never opens it"
    );
    page.settle().await;
    assert!(!line(&page));
    assert!(drag_at("drop", 100.0, &data));
    page.settle_later().await;
    assert!(page.sent.is_empty(), "{:?}", page.sent);
    let told = page.texts(".ambre-toast");
    assert!(
        told.iter().any(|told| told.contains("not change it")),
        "{told:?}"
    );
}
