use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// Each word names its call and reads back whole. Any other text is no word.
#[wasm_bindgen_test]
fn a_word_reads_back_and_a_stranger_is_none() {
    let call = Id::<Call>::mint();
    for word in [Word::Answered(call), Word::Told(call)] {
        assert_eq!(Word::read(&word.text()), Some(word));
    }
    for text in ["", "answered", "answered nobody", "left the page", "told "] {
        assert_eq!(Word::read(text), None, "{text:?}");
    }
}
