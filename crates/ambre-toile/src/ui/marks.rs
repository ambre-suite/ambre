//! What the selection carries besides its look: its link, and the emoji the
//! user put on it. The panel, the bar, the menu and the phone sheet all read it
//! (`TOILE-UI-563`).

use ambre_core::{Commands, StaticKey};

use crate::message::{DisplayElement, LinkTarget, OwnReactions};
use ambre_core::id::{Element, Id};

/// The link and the reactions of the selection, as each surface shows them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    /// The link of the one selected element.
    pub link: Option<LinkTarget>,
    /// What the user has on every selected element.
    pub own: OwnReactions,
}

impl Marks {
    /// The marks of `selection`, whose data is `selected`.
    pub fn of(selection: &[Id<Element>], selected: &[DisplayElement], own: &OwnReactions) -> Self {
        let link = match selection {
            [id] => selected
                .iter()
                .find(|e| e.id == *id)
                .and_then(|e| e.link.clone()),
            _ => None,
        };
        Self {
            link,
            own: own.clone(),
        }
    }

    /// Whether the entry of `id` reads pressed: the user has its emoji on
    /// every selected element, or the element has a link.
    pub fn holds(&self, id: StaticKey<Commands>) -> bool {
        if id == super::menu_bar::LINK_SET {
            return self.link.is_some();
        }
        super::menu::REACTION_EMOJI
            .iter()
            .any(|(command, emoji)| *command == id && self.own.emoji.as_ref() == Some(emoji))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;
