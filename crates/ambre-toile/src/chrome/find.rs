//! The find panel of a board: what it offers, and the command each ask
//! becomes (`toile-find`). A board replaces nothing: a note is a drawing as
//! much as a text.

use ambre_bus::app::find::FindQuery;
use ambre_chrome::{FindAsk, FindMode, FindPort, FindRules, FindToggle, FindWalk, SearchOn};
use ambre_core::id::{Element, Id};
use ambre_core::{CaseMatch, StepDirection, WordMatch};
use leptos::prelude::*;

use crate::message::{FindOptions, FindResults, ToileCommand};

const RULES: FindRules = FindRules {
    toggles: &[FindToggle::MatchCase, FindToggle::WholeWord],
    most: FindMode::Find,
    search: SearchOn::Typing,
};

/// The find panel of a board, and the hit its next step resumes from.
#[derive(Clone, Copy)]
pub struct BoardFind {
    pub port: FindPort,
    focus: RwSignal<Option<Id<Element>>>,
}

impl BoardFind {
    #[must_use]
    pub fn new() -> Self {
        Self {
            port: FindPort::new(&RULES),
            focus: RwSignal::new(None),
        }
    }

    /// Take the answer to a search. It names the hits, and the one the board
    /// shows.
    pub fn found(self, results: &FindResults) {
        self.focus.set(results.focus.clone());
        self.port.found(
            crate::ui::find::active_index(&results.hits, results.focus.as_ref()),
            ambre_core::index::Len::of(results.hits.len()),
        );
    }

    /// The command `ask` becomes, `None` for a replacement.
    pub(super) fn command(self, ask: FindAsk) -> Option<ToileCommand> {
        let (terms, walk) = match ask {
            FindAsk::Search(terms, walk) => (terms, walk),
            FindAsk::Close => (None, FindWalk::Fresh),
            FindAsk::Replace { .. } => return None,
        };
        let (from, direction) = match walk {
            FindWalk::Fresh => (None, StepDirection::Forward),
            FindWalk::Step(direction) => (self.focus.get_untracked(), direction),
        };
        Some(ToileCommand::Find {
            query: terms.map(|terms| {
                let options = FindOptions {
                    case: terms.pick(FindToggle::MatchCase, CaseMatch::Sensitive),
                    word: terms.pick(FindToggle::WholeWord, WordMatch::WholeWord),
                };
                FindQuery::new(terms.text, options)
            }),
            from,
            direction,
        })
    }
}

impl Default for BoardFind {
    fn default() -> Self {
        Self::new()
    }
}
