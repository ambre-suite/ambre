//! The form state of the emoji picker
//! (`specs/5-Murmure/features/ambre-spec-murmure-emoji.md`, `CHROME-693`).
//!
//! The member types a name, and the table narrows to it. The relay opens the
//! picker for a composer or a message. The view is `chrome::EmojiPicker`.

use ambre_bus::Emoji;

use crate::ui::commands::Picking;
use crate::ui::emoji::{EmojiEntry, search};

/// What the picker decides from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    /// What the relay last opened the picker for, `None` while it is closed.
    picking: Option<Picking>,
    query: String,
}

/// What happened to the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// The relay opened or closed the picker.
    Placed(Option<Picking>),
    Typed(String),
    /// Enter in the field.
    EnterPressed,
    /// A press on one emoji of the grid.
    Picked(Emoji),
    /// Cancel, Escape or the backdrop.
    Dismissed,
}

/// What the view does for the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// Hand the emoji to what the picker is open for, which closes it.
    Pick(Emoji),
    /// Close the picker.
    Close,
}

impl State {
    pub fn update(&mut self, msg: Msg) -> Vec<Ask> {
        match msg {
            Msg::Placed(picking) => {
                if picking != self.picking {
                    self.query.clear();
                    self.picking = picking;
                }
                Vec::new()
            }
            Msg::Typed(text) => {
                self.query = text;
                Vec::new()
            }
            Msg::EnterPressed => self
                .matches()
                .first()
                .map(|entry| Ask::Pick(entry.emoji.clone()))
                .into_iter()
                .collect(),
            Msg::Picked(emoji) => vec![Ask::Pick(emoji)],
            Msg::Dismissed => vec![Ask::Close],
        }
    }

    /// What the picker is open for, `None` while it is closed.
    #[must_use]
    pub const fn picking(&self) -> Option<Picking> {
        self.picking
    }

    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The emoji the grid shows, in table order.
    #[must_use]
    pub fn matches(&self) -> Vec<&'static EmojiEntry> {
        search(&self.query)
    }
}

#[cfg(test)]
#[path = "emoji_form_state_tests.rs"]
mod tests;
