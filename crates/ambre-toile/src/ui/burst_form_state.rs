//! The form state of a burst of the style panel (`ambre-spec-toile-styles.md`,
//! `CHROME-693`).
//!
//! A drag in a colour picker, or a run of presses on a stepper, changes one
//! field many times. The changes wait here and leave as one command, so one
//! undo takes the burst back. They hold what the user changed and nothing the
//! panel showed (`CHROME-688`). They name the elements it showed
//! (`TOILE-UI-540`). The view is `chrome::toile_panel`.

use super::panel::PanelEdit;
use super::style::Styled;
use crate::message::{LookEdit, TextEdit};

/// A write that waits: the elements it names, and what the user changed there.
#[derive(Clone, PartialEq, Debug)]
pub enum Held {
    /// Fields of the look.
    Look(Styled, Vec<LookEdit>),
    /// One field of the look of the text.
    Text(Styled, TextEdit),
}

impl From<Held> for PanelEdit {
    fn from(held: Held) -> Self {
        match held {
            Held::Look(on, edits) => Self::Look(on, edits),
            Held::Text(on, edit) => Self::Text(on, edit),
        }
    }
}

/// What the burst decides from.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct State {
    waiting: Vec<Held>,
}

/// What happened to the burst.
#[derive(Clone, PartialEq, Debug)]
pub enum Msg {
    /// A control changed one field.
    Changed(Held),
    /// No control changed one for the delay of the panel.
    Settled,
}

/// What the view does for the burst.
#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    /// Start the delay of the panel again.
    Wait,
    /// Send these writes, in order, as one command.
    Send(Vec<Held>),
}

impl Held {
    /// Add this write to those that wait. It joins a look of the same
    /// elements, and replaces a text edit of the same field there. A write to
    /// other elements stays apart (`TOILE-UI-540`).
    fn wait_in(self, waiting: &mut Vec<Self>) {
        match self {
            Self::Look(on, edits) => {
                let held = waiting.iter_mut().find_map(|w| match w {
                    Self::Look(to, held) if *to == on => Some(held),
                    _ => None,
                });
                match held {
                    Some(held) => edits.into_iter().for_each(|e| e.wait_in(held)),
                    None => waiting.push(Self::Look(on, edits)),
                }
            }
            Self::Text(on, edit) => {
                let field = std::mem::discriminant(&edit);
                waiting.retain(|w| {
                    !matches!(w, Self::Text(to, held)
                        if *to == on && std::mem::discriminant(held) == field)
                });
                waiting.push(Self::Text(on, edit));
            }
        }
    }
}

impl State {
    /// Every decision of the burst.
    pub fn update(&mut self, msg: Msg) -> Vec<Ask> {
        match msg {
            Msg::Changed(edit) => {
                edit.wait_in(&mut self.waiting);
                vec![Ask::Wait]
            }
            Msg::Settled if self.waiting.is_empty() => Vec::new(),
            Msg::Settled => vec![Ask::Send(std::mem::take(&mut self.waiting))],
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "burst_form_state_tests.rs"]
mod tests;
