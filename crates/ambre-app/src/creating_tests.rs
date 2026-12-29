//! The tests of what a create hands to the page the browser loads for it.

use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// A page just created `document_id` here, and leaves for it.
fn left_for(document_id: Id<Document>) {
    FRESH.set(Some(document_id));
    leave_for(document_id);
}

/// The next page of the tab, which holds nothing of the last one.
fn boot_on(document_id: Id<Document>) {
    FRESH.set(None);
    LETTERS.set(Letters::Here);
    arrive(Some(document_id));
}

/// What the storage of the tab holds of a create.
fn stored() -> [Option<String>; 2] {
    [&FRESH_KEY, &LOST_KEY].map(|key| {
        web_sys::window()
            .unwrap()
            .session_storage()
            .unwrap()
            .unwrap()
            .get_item(key.as_str())
            .unwrap()
    })
}

/// `CHROME-750`: the page the browser loads for a new document keeps its first
/// letters. A reload of that page drops what is typed, and so does the page of
/// another document.
#[wasm_bindgen_test]
fn the_page_loaded_for_a_new_document_keeps_its_first_letters() {
    let id = Id::<Document>::mint();
    left_for(id);
    boot_on(id);
    assert_eq!(typed_into(DocType::Prose, id), Typed::Kept);
    assert_eq!(typed_into(DocType::Toile, id), Typed::Dropped);
    assert_eq!(take_letters(), Letters::Here);
    boot_on(id);
    assert_eq!(typed_into(DocType::Prose, id), Typed::Dropped, "a reload");

    left_for(id);
    let other = Id::<Document>::mint();
    boot_on(other);
    assert_eq!(typed_into(DocType::Prose, other), Typed::Dropped);
    boot_on(id);
    assert_eq!(typed_into(DocType::Prose, id), Typed::Dropped, "read once");
}

/// `CHROME-750`: a document that existed before keeps nothing across a load.
#[wasm_bindgen_test]
fn a_page_that_leaves_for_an_existing_document_records_nothing() {
    FRESH.set(Some(Id::<Document>::mint()));
    LETTERS.set(Letters::Here);
    leave_for(Id::<Document>::mint());
    typed(Held::Some);
    assert_eq!(stored(), [None, None]);
}

/// `CHROME-751`: a letter typed on the page that leaves is told lost on the
/// next one, once. The storage of the tab holds the document alone.
#[wasm_bindgen_test]
fn a_letter_typed_on_the_page_that_leaves_is_told_lost() {
    let id = Id::<Document>::mint();
    left_for(id);
    typed(Held::None);
    assert_eq!(stored(), [Some(id.to_string()), None], "no letter yet");
    assert_eq!(take_letters(), Letters::Leaving, "reading keeps the mark");
    typed(Held::Some);
    assert_eq!(stored(), [Some(id.to_string()), Some(id.to_string())]);
    boot_on(id);
    assert_eq!(take_letters(), Letters::Lost);
    assert_eq!(take_letters(), Letters::Here, "told once");
    assert_eq!(stored(), [None, None]);
}
