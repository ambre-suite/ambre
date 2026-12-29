//! The form state of the dialog that names a direct message (the Murmure
//! channels spec, `CHROME-693`).
//!
//! An empty name is an answer: the direct message then shows its people. The
//! view is `chrome::direct`.

use ambre_core::id::{Channel, Id};
use ambre_core::{Name, Validated};

/// What the dialog decides from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The direct message to name, `None` while the dialog is closed.
    channel: Option<Id<Channel>>,
    text: String,
}

/// What happened to the dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    /// The row of the menu was pressed. `name` is the one a member gave.
    Opened {
        channel: Id<Channel>,
        name: Option<Validated<Name>>,
    },
    Typed(String),
    Submitted,
    /// Cancel, Escape or the backdrop.
    Dismissed,
}

/// What the view does outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Write the name, or take it away.
    Name {
        channel: Id<Channel>,
        name: Option<Validated<Name>>,
    },
}

impl State {
    /// Take `msg` in, and answer what the view does outside.
    pub fn update(&mut self, msg: Msg) -> Option<Ask> {
        match msg {
            Msg::Opened { channel, name } => {
                *self = Self {
                    channel: Some(channel),
                    text: name.map(Validated::into_string).unwrap_or_default(),
                };
                None
            }
            Msg::Typed(text) => {
                self.text = text;
                None
            }
            Msg::Submitted => {
                let channel = self.channel?;
                let name = Validated::<Name>::parse(self.text.trim()).ok()?;
                *self = Self::default();
                Some(Ask::Name {
                    channel,
                    name: (!name.as_str().is_empty()).then_some(name),
                })
            }
            Msg::Dismissed => {
                *self = Self::default();
                None
            }
        }
    }

    /// The direct message to name, `None` while the dialog is closed.
    #[must_use]
    pub fn channel(&self) -> Option<Id<Channel>> {
        self.channel
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the text passes the budget of a name (`MURMURE-579`).
    #[must_use]
    pub fn is_too_long(&self) -> bool {
        Validated::<Name>::parse(self.text.trim()).is_err()
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "direct_name_form_state_tests.rs"]
mod tests;
