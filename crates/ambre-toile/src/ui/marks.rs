//! What the selection carries besides its look: its link, and the emoji and
//! the vote the user put on it. The panel, the bar, the menu and the phone sheet all read it
//! (`TOILE-UI-563`).

use ambre_core::{Commands, StaticKey};

use crate::message::{DisplayElement, ElementKind, LinkTarget, OwnReactions, Voted};
use ambre_core::id::{Element, Id};

ambre_core::define_flag! {
    /// Whether the selection is one note, which takes a vote (`TOILE-UI-581`).
    pub enum Votable {
        No,
        Yes,
    }
}

/// The link and the reactions of the selection, as each surface shows them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    /// The link of the one selected element.
    pub link: Option<LinkTarget>,
    /// What the user has on every selected element.
    pub own: OwnReactions,
    pub votable: Votable,
}

impl Marks {
    /// The marks of `selection`, whose data is `selected`.
    pub fn of(selection: &[Id<Element>], selected: &[DisplayElement], own: &OwnReactions) -> Self {
        let lone = match selection {
            [id] => selected.iter().find(|e| e.id == *id),
            _ => None,
        };
        Self {
            link: lone.and_then(|e| e.link.clone()),
            votable: <Votable as ambre_core::Flag>::from_bool(
                lone.is_some_and(|e| e.kind == ElementKind::Sticky),
            ),
            own: own.clone(),
        }
    }

    /// Whether the entry of `id` reads pressed. The user has its emoji on every
    /// selected element, or voted for the note, or the element has a link.
    pub fn holds(&self, id: StaticKey<Commands>) -> bool {
        if id == super::menu_bar::LINK_SET {
            return self.link.is_some();
        }
        if id == super::menu::VOTE {
            return self.own.vote == Voted::Yes;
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
