//! What a reader does with a misspelled word
//! (`features/ambre-spec-prose-spell-check.md`).

use super::axes::DocChar;
use super::block::BlockId;
use ambre_core::index::Span;
use ambre_core::{CommandNames, StaticKey};

/// One command on the misspelled word at a range.
#[derive(Clone, Debug, PartialEq)]
pub enum SpellingCommand {
    /// Ask for the corrections of the misspelled word at `range`. It writes
    /// nothing, and the answer is [`ProseEvent::SpellingSuggestions`].
    ///
    /// [`ProseEvent::SpellingSuggestions`]: super::ProseEvent::SpellingSuggestions
    SuggestSpelling {
        block_id: BlockId,
        range: Span<DocChar>,
    },
    /// Replace the misspelled word at `range` with `replacement`, as an
    /// ordinary edit (`PROSE-FEAT-109`).
    CorrectSpelling {
        block_id: BlockId,
        range: Span<DocChar>,
        replacement: ambre_core::Validated<ambre_convert::spelling::SpellWord>,
    },
    /// Stop underlining the word at `range` for this reader, for the session.
    /// It writes nothing (`PROSE-FEAT-108`).
    IgnoreSpelling {
        block_id: BlockId,
        range: Span<DocChar>,
    },
    /// Add the misspelled word at `range` to the reader's personal
    /// dictionary. The Logic thread writes it into the reader's settings,
    /// and the document receives nothing (`PROSE-FEAT-043`,
    /// `PROSE-FEAT-108`).
    AddToDictionary {
        block_id: BlockId,
        range: Span<DocChar>,
    },
}

impl SpellingCommand {
    /// What the person was doing, as a refusal names it.
    pub(super) fn name(&self) -> StaticKey<CommandNames> {
        StaticKey::new(match self {
            Self::SuggestSpelling { .. } => "asking for spelling suggestions",
            Self::CorrectSpelling { .. } => "correcting the spelling",
            Self::IgnoreSpelling { .. } => "ignoring the word",
            Self::AddToDictionary { .. } => "adding the word to the dictionary",
        })
    }
}
