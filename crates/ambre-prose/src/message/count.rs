//! The word count: the count kinds and the four counts of the text
//! (`features/ambre-spec-prose-word-count.md`).

use super::axes::Page;
use ambre_core::Count;
use ambre_core::index::Len;

/// A number of words, as Unicode word boundaries split the text.
pub enum Words {}

impl ambre_core::NarrowCount for Words {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WordTotal");
}

/// A number of grapheme clusters: the characters a reader counts.
pub enum Graphemes {}

impl ambre_core::NarrowCount for Graphemes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("GraphemeCount");
}

/// A number of paragraphs that hold a visible character.
pub enum Paragraphs {}

impl ambre_core::NarrowCount for Paragraphs {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ParagraphCount");
}

/// The five figures of the status bar (`features/ambre-spec-prose-word-count.md`).
///
/// Four are counts of the text. The fifth is read off the layout, and each
/// half is refreshed by its own trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WordCount {
    pub words: Count<Words>,
    /// Grapheme clusters that are not whitespace (`PROSE-FEAT-039`,
    /// `PROSE-FEAT-121`).
    pub characters: Count<Graphemes>,
    /// The same clusters, whitespace and paragraph breaks included: the
    /// count the status bar shows (`PROSE-FEAT-120`).
    pub characters_with_spaces: Count<Graphemes>,
    pub paragraphs: Count<Paragraphs>,
    /// From the layout, never from the count (`PROSE-FEAT-038`).
    pub pages: Len<Page>,
}

/// An empty document lays out one blank page, so a count taken before any
/// layout reads one page, never zero.
impl Default for WordCount {
    fn default() -> Self {
        Self {
            words: Count::default(),
            characters: Count::default(),
            characters_with_spaces: Count::default(),
            paragraphs: Count::default(),
            pages: Len::<Page>::new(1),
        }
    }
}
