// ambre-chrome/src/debounce.rs
// ============================================================================
// A tiny debounce helper for chrome controls that must coalesce a burst of
// rapid edits into a single downstream action. Dragging the Toile style
// inspector's opacity slider emits ONE `RestyleElements`, not one per pixel
// (`toile-styles`, "edits are debounced").
//
// It wraps leptos' `set_timeout_with_handle`, the same timer facility the toast
// host uses. Each `call` drops the call still held and waits again, so the
// closure runs only once the caller has been quiet for `delay`.
//
// A press anywhere runs the held call first (`CHROME-689`). The press can
// select another cell or shape, and the call must reach what the drag was on.
// The listener is in the capture phase, so it runs before what the press is on.
//
// The held call lives in a leptos `StoredValue`, so `Debouncer` is `Copy + Send
// + Sync`. It drops straight into the `Callback` / event closures a component
// hands to `ColorPopover` and friends (leptos requires those be `Send + Sync`).
// ============================================================================

use std::time::Duration;

/// How long a drag must rest before its value leaves as a command. Short
/// enough to read as live, long enough to fold a burst into one command.
pub const DRAG_DEBOUNCE: Duration = Duration::from_millis(120);

/// A rescheduling debouncer. `Copy`, so a component keeps one and hands it to
/// several event handlers.
#[derive(Clone, Copy)]
pub struct Debouncer {
    // The call in flight, replaced on each call. Arena-stored so the whole
    // struct stays `Copy + Send + Sync`.
    #[cfg(target_arch = "wasm32")]
    held:
        leptos::prelude::StoredValue<Option<crate::held_call::Held>, leptos::prelude::LocalStorage>,
}

impl Debouncer {
    /// A fresh debouncer with no timer pending. Must be called inside a reactive
    /// owner (a component body), like every leptos stored value.
    pub fn new() -> Self {
        Self {
            #[cfg(target_arch = "wasm32")]
            held: leptos::prelude::StoredValue::new_local(None),
        }
    }

    /// Schedule `f` to run after `delay` or at the next press, dropping any
    /// still-held call. On a non-wasm host (tests) there is no event loop, so
    /// `f` runs immediately. The debounce is a wasm-only concern, and host tests
    /// want the effect synchronously.
    #[cfg(target_arch = "wasm32")]
    pub fn call(&self, delay: Duration, f: impl FnOnce() + 'static) {
        use leptos::prelude::*;
        self.held.update_value(|held| {
            if let Some(old) = held.take() {
                old.cancel();
            }
            *held = Some(crate::held_call::Held::new(delay, Box::new(f)));
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn call(&self, _delay: Duration, f: impl FnOnce() + 'static) {
        f();
    }
}

impl Default for Debouncer {
    fn default() -> Self {
        Self::new()
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "debounce_tests.rs"]
mod tests;
