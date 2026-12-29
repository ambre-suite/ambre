//! What the message list of the page holds, for a belt that failed. A release
//! build carries none of it, as it carries no development sign-in.

use std::cell::RefCell;
use wasm_bindgen::prelude::wasm_bindgen;

/// Reads the rows of the list on screen.
type Read = Box<dyn Fn() -> Vec<String>>;

thread_local! {
    /// The reader of the list the page shows, once a channel view exists.
    static READ: RefCell<Option<Read>> = const { RefCell::new(None) };
}

/// Keeps `read`, which reads the list of the view the canvas took.
pub(crate) fn install(read: impl Fn() -> Vec<String> + 'static) {
    READ.with(|slot| *slot.borrow_mut() = Some(Box::new(read)));
}

/// The segments `meta` lists, then each row the list holds, oldest first.
#[wasm_bindgen]
pub fn held_rows() -> String {
    READ.with(|slot| {
        let slot = slot.borrow();
        slot.as_ref().map(|read| read().join("\n"))
    })
    .unwrap_or_default()
}
