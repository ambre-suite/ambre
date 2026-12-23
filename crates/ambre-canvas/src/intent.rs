// ambre-canvas/src/intent.rs
// ============================================================================
// One-shot UI intents: canvas->DOM signal for "open a floating chrome surface
// now" pulses (`trame-shared-filter`). Unlike `AnchorPublisher`, which the view
// re-publishes every frame and the chrome reads non-destructively, these carry
// a single edge. The view raises the flag on a click. The launcher consumes it
// once per frame and resets it.
//
// First user: the in-canvas autofilter button. A left-click on the button can
// not reach the DOM `FilterPopover` directly (the view only owns canvas input).
// It selects the button's column and raises this flag. The launcher then opens
// the popover through the same path as the context-menu entry.
//
// Pure value plumbing (an `Rc<Cell<bool>>`): compiles on every target, depends
// on no UI framework. Lives on the UI thread only, so it stays `!Send`.
// ============================================================================

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ambre_core::{Point, Px, View};

/// Messages the view asks the shell to show the user. The view queues one
/// when something it was doing failed in a way the board cannot show. The
/// shell takes the queue once per frame and raises each as a warning notice.
/// Cheap to clone (shared `Rc<RefCell>`).
#[derive(Clone, Default)]
pub struct NoticePublisher {
    queue: Rc<RefCell<Vec<String>>>,
}

impl NoticePublisher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue one message for the shell.
    pub fn publish(&self, message: impl Into<String>) {
        self.queue.borrow_mut().push(message.into());
    }

    /// Take every queued message, oldest first, leaving the queue empty.
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.queue.borrow_mut())
    }
}

/// One-slot, take-once signal: the view raises the flag (`publish`), the chrome
/// consumes it once per frame (`take`, which resets it). Cheap to clone (shared
/// `Rc<Cell>`).
#[derive(Clone, Default)]
pub struct FilterOpenPublisher {
    slot: Rc<Cell<bool>>,
}

impl FilterOpenPublisher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Raise the "open the filter popover" intent.
    pub fn publish(&self) {
        self.slot.set(true);
    }

    /// Consume the intent, returning `true` exactly once per `publish`.
    pub fn take(&self) -> bool {
        self.slot.replace(false)
    }
}

/// One-slot, take-once signal that opens the values of a list cell
/// (`trame-cell-editing`). The view raises it with the bottom-left corner of
/// the active cell, where the dropdown opens. The launcher takes it once per
/// frame. Cheap to clone (shared `Rc<Cell>`).
#[derive(Clone, Default)]
pub struct ListOpenPublisher {
    slot: Rc<Cell<Option<Point<Px<View>>>>>,
}

impl ListOpenPublisher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Raise the "open the list of values" intent, at `at` on the canvas.
    pub fn publish(&self, at: Point<Px<View>>) {
        self.slot.set(Some(at));
    }

    /// Consume the intent, returning the point exactly once per `publish`.
    pub fn take(&self) -> Option<Point<Px<View>>> {
        self.slot.take()
    }
}
