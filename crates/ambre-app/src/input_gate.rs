//! What the page takes of the keyboard while a document opens
//! (`ambre-spec-launcher.md` section 2, loading).
//!
//! The loading screen covers a page nobody has seen yet. A letter played
//! into it later would land in a cell or a paragraph the user never saw. So
//! the gate drops what comes while it is closed. A document just created
//! here is empty, and its user knows it: there the letters wait instead.

use ambre_canvas::InputEvent;
use ambre_chrome::commands::Key;
use ambre_draw::Consumed;

/// The most inputs a new document holds while it opens. The open takes well
/// under a second, and a held key must not grow the list without end.
const HELD: usize = 256;

/// What the letters typed during an open become.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Typed {
    /// Nothing: the document exists, and the user has not seen it.
    Dropped,
    /// The first letters of a document just created here.
    Kept,
}

/// Whether a closed gate holds anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    Some,
    None,
}

/// Whether the input of the page reaches its view.
#[derive(Default)]
pub(crate) enum InputGate {
    /// The view takes each input.
    #[default]
    Open,
    /// The document opens, and each input is dropped.
    Closed,
    /// The new document opens, and what is typed waits, in order.
    Holding(Vec<InputEvent>),
}

impl InputGate {
    /// A document opens: nothing reaches its view until [`open`](Self::open).
    pub(crate) fn close(&mut self, typed: Typed) {
        *self = match typed {
            Typed::Dropped => Self::Closed,
            Typed::Kept => Self::Holding(Vec::new()),
        };
    }

    /// The answer of a closed gate to `ev`, or `None` when the view takes it.
    /// A character key is left to the browser, which hands its text next.
    pub(crate) fn stop(&mut self, ev: &InputEvent) -> Option<Consumed> {
        let held = match self {
            Self::Open => return None,
            Self::Closed => return Some(Consumed::No),
            Self::Holding(held) => held,
        };
        let (kept, consumed) = match ev {
            InputEvent::Text { text } | InputEvent::CompositionEnd { text } => {
                (InputEvent::Text { text: text.clone() }, Consumed::No)
            }
            InputEvent::Key {
                key: Key::Enter | Key::Backspace,
                ..
            } => (ev.clone(), Consumed::Yes),
            _ => return Some(Consumed::No),
        };
        if held.len() < HELD {
            held.push(kept);
        }
        Some(consumed)
    }

    /// The view shows its document: it takes each input from now on. A
    /// document just created here answers what it takes first.
    pub(crate) fn open(&mut self) -> Option<Vec<InputEvent>> {
        match std::mem::take(self) {
            Self::Holding(held) => Some(held),
            Self::Open | Self::Closed => None,
        }
    }

    /// The document will not open: drop what waits, and answer whether
    /// anything did.
    pub(crate) fn give_up(&mut self) -> Held {
        std::mem::replace(self, Self::Closed).letters()
    }

    /// Whether letters wait for the new document.
    pub(crate) fn letters(&self) -> Held {
        match self {
            Self::Holding(held) if !held.is_empty() => Held::Some,
            Self::Holding(_) | Self::Open | Self::Closed => Held::None,
        }
    }

    /// Whether an input is stopped now.
    pub(crate) fn is_closed(&self) -> bool {
        !matches!(self, Self::Open)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "input_gate_tests.rs"]
mod tests;
