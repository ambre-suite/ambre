//! The answer of one IndexedDB request, which its success or its error callback
//! sends, whichever fires first.

use std::cell::RefCell;
use std::rc::Rc;

use futures_channel::oneshot;

/// The sending half of one request's answer, shared by its success and error
/// callbacks: whichever fires first answers, and the other finds it taken.
/// Both callbacks run on the Main thread, so nothing here is shared across
/// threads.
pub(super) struct Answer<T>(Rc<RefCell<Option<oneshot::Sender<T>>>>);

impl<T> Clone for Answer<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T> Answer<T> {
    /// Answer, unless another callback already has. A receiver dropped
    /// meanwhile only means nobody waits for it.
    pub(super) fn send(&self, value: T) {
        if let Some(tx) = self.0.borrow_mut().take() {
            let _ = tx.send(value);
        }
    }
}

/// A one-shot answer: the half the callbacks share, and the half the Main
/// thread awaits.
pub(super) fn answer<T>() -> (Answer<T>, oneshot::Receiver<T>) {
    let (tx, rx) = oneshot::channel();
    (Answer(Rc::new(RefCell::new(Some(tx)))), rx)
}
