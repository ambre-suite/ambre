//! The values of find and replace: the options, a match, and the reason a
//! find is refused (`features/ambre-spec-prose-find-replace.md`).

use super::axes::DocChar;
use super::block::BlockId;
use ambre_core::index::Span;
use ambre_core::{CommandNames, StaticKey};
use std::fmt;

/// The refinements of a Prose search, which a
/// `FindQuery<FindOptions>` carries (`features/ambre-spec-prose-find-replace.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FindOptions {
    pub case: ambre_core::CaseMatch,
    pub word: ambre_core::WordMatch,
    /// [`PatternKind::Regex`] asks for the regular-expression search, unbuilt:
    /// the engine refuses a query that sets it.
    pub pattern: PatternKind,
}

/// How a find reads its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PatternKind {
    /// The text is looked for as it is written.
    #[default]
    Literal,
    /// The text is a regular expression.
    Regex,
}

/// One match: a range of code points inside the body of one block
/// (`PROSE-FEAT-034`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FindMatch {
    pub block_id: BlockId,
    pub range: Span<DocChar>,
}

/// Why a find was refused, the reason a [`ProseRefusal::FindRefused`] carries.
///
/// [`ProseRefusal::FindRefused`]: super::ProseRefusal::FindRefused
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FindRefusal {
    RegexUnbuilt,
    NoSearch,
}

impl FindRefusal {
    /// The words the user reads for it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::RegexUnbuilt => "the regular-expression search is not built",
            Self::NoSearch => "no search is open",
        }
    }
}

impl fmt::Display for FindRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

ambre_core::define_flag! {
    /// Whether the view scrolls to the current match as a list arrives.
    pub enum FindReveal {
        /// The list was read again after an edit: the view stays in place.
        Nothing,
        /// The user searched or replaced: the current match comes into view.
        Match,
    }
}

/// One command of a search. Its debug form prints the length of a
/// replacement, never the text a user typed.
#[derive(Clone, PartialEq)]
pub enum FindCommand {
    /// Open a search, or replace the one open. It writes nothing
    /// (`PROSE-FEAT-151`). `None` is the emptied field: it closes the open
    /// search and the highlight clears (`FIND-005`).
    FindStart {
        query: Option<ambre_bus::app::find::FindQuery<FindOptions>>,
    },
    FindNext,
    FindPrev,
    /// End the session: the query, the matches and the index are dropped
    /// (`PROSE-FEAT-158`).
    FindClose,
    /// Replace the current match with `replacement`.
    ReplaceOne {
        replacement: String,
    },
    /// Replace every match, as one write and one undo item (`FIND-013`).
    ReplaceAll {
        replacement: String,
    },
}

impl fmt::Debug for FindCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut replace = |name: &'static str, text: &String| {
            f.debug_struct(name)
                .field("replacement", &ambre_core::RedactedChars::of(text))
                .finish()
        };
        match self {
            Self::ReplaceOne { replacement } => replace("ReplaceOne", replacement),
            Self::ReplaceAll { replacement } => replace("ReplaceAll", replacement),
            Self::FindStart { query } => f.debug_struct("FindStart").field("query", query).finish(),
            Self::FindNext => f.write_str("FindNext"),
            Self::FindPrev => f.write_str("FindPrev"),
            Self::FindClose => f.write_str("FindClose"),
        }
    }
}

impl FindCommand {
    /// What the person was doing, as a refusal names it.
    pub(super) fn name(&self) -> StaticKey<CommandNames> {
        StaticKey::new(match self {
            Self::FindStart { .. } => "searching",
            Self::FindNext => "going to the next match",
            Self::FindPrev => "going to the previous match",
            Self::FindClose => "closing the search",
            Self::ReplaceOne { .. } => "replacing the match",
            Self::ReplaceAll { .. } => "replacing every match",
        })
    }
}
