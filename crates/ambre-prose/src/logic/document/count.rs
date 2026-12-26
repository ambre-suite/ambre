//! The word count: four counts of the text, and the page count beside them
//! (`features/ambre-spec-prose-word-count.md`).
//!
//! Nothing here writes. The counts are a function of the text, recomputed on
//! demand and stored nowhere (`PROSE-FEAT-018`). The page count is not a count
//! at all: the engine stamps it from the layout it last took.
//!
//! **The units.** A character is a grapheme cluster, the unit a reader sees
//! (`PROSE-FEAT-039`). A word is a UAX #29 word segment holding a letter or a
//! digit, so a string of punctuation counts nothing and `3.14` counts one. A
//! paragraph is a text block holding a visible character, so the empty
//! paragraph a new document opens on counts nothing (`PROSE-FEAT-122`).

use ambre_core::Count;
use loro::LoroDoc;
use unicode_segmentation::UnicodeSegmentation;

use crate::logic::Roots;
use crate::logic::document;
use crate::message::{Graphemes, Paragraphs, WordCount, Words};

/// The four text counts of the whole document, `pages` left at zero.
///
/// Every text block of the tree is counted, the ones inside a table cell
/// included, in the order of the document flow. A table of contents stores no
/// text, so it adds nothing.
#[must_use]
pub fn compute_word_count(document: &LoroDoc, roots: &Roots) -> WordCount {
    let mut count = WordCount::default();
    let Some(tree) = document::blocks_read(document, roots) else {
        return count;
    };
    // The flow starts at the body roots, so a band is never counted. It is
    // walked with a stack of its own, whatever the depth a peer gave the
    // tree (`PROSE-140`).
    for block in document::live_flow(&tree) {
        let has_body = document::block_type_of(&tree, &block).is_some_and(|t| t.has_body());
        if has_body {
            add_block(
                &document::get_block_text(document, &block.id()).to_string(),
                &mut count,
            );
        }
    }
    count
}

/// The words of `text`: the UAX #29 word segments that hold a letter or a
/// digit.
#[must_use]
pub fn words_in(text: &str) -> Count<Words> {
    Count::<Words>::of(text.unicode_words().count())
}

/// Add one block's text to the running counts.
///
/// The break between two paragraphs is whitespace the tree does not store. It
/// counts once with the spaces, between two blocks that each hold a visible
/// character, and never without them (`PROSE-FEAT-120`, `PROSE-FEAT-121`).
pub(in crate::logic) fn add_block(text: &str, count: &mut WordCount) {
    let mut clusters = 0_usize;
    let mut visible = 0_usize;
    for cluster in text.graphemes(true) {
        clusters += 1;
        if !cluster.chars().all(char::is_whitespace) {
            visible += 1;
        }
    }
    // A document past four billion clusters reads as the largest figure
    // rather than wrapping: every count holds at its top.
    count.words = count.words.plus(words_in(text));
    count.characters = count.characters.plus(Count::<Graphemes>::of(visible));
    count.characters_with_spaces = count
        .characters_with_spaces
        .plus(Count::<Graphemes>::of(clusters));
    if visible == 0 {
        return;
    }
    if count.paragraphs > Count::<Paragraphs>::ZERO {
        count.characters_with_spaces = count.characters_with_spaces.incremented();
    }
    count.paragraphs = count.paragraphs.incremented();
}

/// The unit tests of the `count` module.
#[cfg(test)]
#[path = "count_tests.rs"]
mod tests;
