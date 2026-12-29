//! A mount for the wasm tests of the shell that cleans all it mounted.

use leptos::prelude::*;

/// A mount whose drop runs the cleanups of all it mounted, the window
/// listeners of a header included. Dropping the handle of a mount alone
/// leaves them while a closure holds its owner, and the next test would
/// hear them.
pub(super) struct Mounted {
    owner: Owner,
    handle: Option<Box<dyn std::any::Any>>,
}

impl Drop for Mounted {
    fn drop(&mut self) {
        self.handle.take();
        self.owner.cleanup();
    }
}

impl Mounted {
    /// What `mount` mounts, under an owner of its own.
    pub(super) fn of<H: 'static>(mount: impl FnOnce() -> H) -> Self {
        let owner = Owner::new();
        let handle = owner.with(mount);
        Self {
            owner,
            handle: Some(Box::new(handle)),
        }
    }
}

/// Mount `view` into `target` under an owner of its own.
pub(super) fn mount_owned<N: IntoView + 'static>(
    target: web_sys::HtmlElement,
    view: impl FnOnce() -> N + 'static,
) -> Mounted {
    Mounted::of(|| leptos::mount::mount_to(target, view))
}
