// ambre-trame/src/ui/name_box_form_state.rs
// ============================================================================
// The state of the box on the left of the formula bar
// (`features/ambre-spec-trame-named-ranges.md` section 4, `CHROME-693`).
//
// The box reads the selection, or its name. A typed reference or a known name
// goes to its cells. A new name names the selection. The view is
// `chrome::name_box`.
// ============================================================================

use super::names::{NameList, typed_name};
use super::typed_range::typed_range;
use crate::message::{GoTo, TrameCommand};

/// What the user types in the box, if anything.
#[derive(Clone, Default, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct State {
    typed: Option<Typed>,
}

/// A text of the box that is not the selection's.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
struct Typed {
    text: String,
    read: Read,
}

/// Whether the text of the box leads somewhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Read {
    /// It does, or nobody pressed Enter on it yet.
    #[default]
    Fine,
    /// Enter was pressed on a text that is no cell and no name.
    Unknown,
}

/// What Enter reads beside the text of the box.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Around {
    pub names: NameList,
    /// The reference of the selection, which a new name covers.
    pub selection: String,
    pub writes: Writes,
}

ambre_core::define_flag! {
    /// Whether the user may name cells.
    pub enum Writes {
        /// A reader goes to a name, and gives none (`CHROME-696`).
        No,
        /// A writer names the selection.
        Yes,
    }
}

/// What happened to the box.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Msg {
    Typed(String),
    Entered(Around),
    /// Escape was pressed, or the focus left.
    Left,
}

impl State {
    /// Take `msg` in, and answer the command it asks for.
    pub fn update(&mut self, msg: Msg) -> Option<TrameCommand> {
        match msg {
            Msg::Typed(text) => {
                self.typed = Some(Typed {
                    text,
                    read: Read::Fine,
                });
                None
            }
            Msg::Left => {
                self.typed = None;
                None
            }
            Msg::Entered(around) => {
                let typed = self.typed.as_mut()?;
                let command = command(typed.text.trim(), around);
                match command {
                    Some(_) => self.typed = None,
                    None => typed.read = Read::Unknown,
                }
                command
            }
        }
    }

    /// The text the box shows, over the `label` of the selection.
    #[must_use]
    pub fn text(&self, label: String) -> String {
        self.typed.as_ref().map_or(label, |t| t.text.clone())
    }

    #[must_use]
    pub fn read(&self) -> Read {
        self.typed.as_ref().map(|t| t.read).unwrap_or_default()
    }
}

/// What Enter on `text` does. `None` when the text leads nowhere.
fn command(text: &str, around: Around) -> Option<TrameCommand> {
    if let Some(range) = typed_range(text) {
        return Some(TrameCommand::GoTo(GoTo::Cells(range)));
    }
    let name = typed_name(text)?;
    if around.names.names.iter().any(|entry| entry.name == name) {
        return Some(TrameCommand::GoTo(GoTo::Name(name)));
    }
    (around.writes == Writes::Yes).then_some(TrameCommand::DefineName {
        name,
        reference: around.selection,
    })
}

#[cfg(test)]
#[path = "name_box_form_state_tests.rs"]
mod tests;
