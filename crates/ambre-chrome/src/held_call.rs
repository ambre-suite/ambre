//! The call a [`Debouncer`](crate::Debouncer) holds until its timer ends or
//! the user presses somewhere.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::set_timeout_with_handle;
use leptos::wasm_bindgen::JsCast;
use leptos::wasm_bindgen::prelude::Closure;

/// The held call, which whoever comes first takes.
type Call = Rc<Cell<Option<Box<dyn FnOnce()>>>>;

/// Run the call, if nothing ran it yet.
fn run(call: &Call) {
    if let Some(f) = call.take() {
        f();
    }
}

/// One held call. The listener leaves with it. The timer stays, so a value
/// the user let go of still lands after its control unmounts.
pub(super) struct Held {
    call: Call,
    press: Closure<dyn FnMut()>,
}

impl Held {
    /// Hold `f` for `delay`, or until the next press anywhere (`CHROME-689`).
    pub(super) fn new(delay: Duration, f: Box<dyn FnOnce()>) -> Self {
        let call: Call = Rc::new(Cell::new(Some(f)));
        let (timed, pressed) = (call.clone(), call.clone());
        let _ = set_timeout_with_handle(move || run(&timed), delay);
        let press = Closure::<dyn FnMut()>::new(move || run(&pressed));
        if let Some(window) = web_sys::window() {
            let _ = window.add_event_listener_with_callback_and_bool(
                "pointerdown",
                press.as_ref().unchecked_ref(),
                true,
            );
        }
        Self { call, press }
    }

    /// Drop the call: a later one of the same burst replaces it.
    pub(super) fn cancel(self) {
        self.call.set(None);
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(window) = web_sys::window() {
            let _ = window.remove_event_listener_with_callback_and_bool(
                "pointerdown",
                self.press.as_ref().unchecked_ref(),
                true,
            );
        }
    }
}
