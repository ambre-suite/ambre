//! The handle a reactive mount hands back to the imperative wiring.

use std::cell::RefCell;
use std::rc::Rc;

/// A handle the shell mount fills and the imperative wiring reads back.
#[cfg(target_arch = "wasm32")]
pub(super) type Slot<T> = Rc<RefCell<Option<T>>>;
