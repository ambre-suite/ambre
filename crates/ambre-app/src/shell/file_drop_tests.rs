use super::super::page::{document, el};
use crate::platform::message_files::tests::{drag, dropped};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_test::wasm_bindgen_test;

/// `CHROME-706`: a sheet takes no file. One is refused on the way and at the
/// drop, over the grid and over the controls. A listener of the page hears its
/// file first, and a text dragged keeps its default.
#[wasm_bindgen_test]
async fn a_file_nothing_takes_never_leaves_the_page() {
    let page = super::super::trame_page::Page::open().await;
    let canvas = el(".ambre-canvas");
    for kind in ["dragover", "drop"] {
        for target in [
            &canvas,
            &el(".ambre-header"),
            document().body().unwrap().as_ref(),
        ] {
            assert!(drag(target, kind, &dropped(&["a.docx"])), "{kind}");
        }
        let text = web_sys::DataTransfer::new().unwrap();
        text.set_data("text/plain", "words").unwrap();
        assert!(!drag(&canvas, kind, &text), "{kind} of a text");
    }
    let taken = std::rc::Rc::new(std::cell::Cell::new(false));
    let heard = std::rc::Rc::clone(&taken);
    let own = Closure::<dyn FnMut(web_sys::DragEvent)>::new(move |e: web_sys::DragEvent| {
        heard.set(!e.default_prevented());
    });
    canvas
        .add_event_listener_with_callback("drop", own.as_ref().unchecked_ref())
        .unwrap();
    drag(&canvas, "drop", &dropped(&["b.png"]));
    assert!(taken.get(), "the page hears the file first");
    drop(page);
}
