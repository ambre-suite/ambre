//! The figures the status bar shows: the words, the characters and the page
//! (`features/ambre-spec-prose-word-count.md section 4`).

use crate::message::{Page, WordCount, Words};
use ambre_core::Count;
use ambre_core::index::Pos;

/// The figures the shared status bar shows (`PROSE-FEAT-040`). They are the
/// words, the characters, and the page the reader is on out of the page
/// count, each one labelled (`PROSE-FEAT-312`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusFigures {
    pub words: String,
    pub characters: String,
    pub page: String,
}

impl StatusFigures {
    /// The labels in the order the status bar shows them.
    #[must_use]
    pub fn labels(&self) -> [&str; 3] {
        [&self.words, &self.characters, &self.page]
    }
}

/// `n` with a mark between each group of three digits: `1,840`.
fn grouped<K: ambre_core::CountKind>(n: Count<K>) -> String {
    let digits = n.get().to_string();
    let mark = ambre_commands::tr!(",");
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3 * mark.len());
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (len - index).is_multiple_of(3) {
            out.push_str(mark);
        }
        out.push(digit);
    }
    out
}

/// A count of words, as the status bar and the head of the panel read it.
pub(crate) fn words_label(count: Count<Words>) -> String {
    let words = if count.get() == 1 {
        ambre_commands::tr!("word")
    } else {
        ambre_commands::tr!("words")
    };
    format!("{} {words}", grouped(count))
}

/// The figures `count` reads as, with the reader on `page`: the first page
/// the canvas shows, the first page while none is laid out.
///
/// Prose hands labels to the slot every application shares, and builds no bar
/// of its own (`PROSE-FEAT-123`). The host renders them in that slot.
#[must_use]
pub fn status_figures(count: &WordCount, page: Pos<Page>) -> StatusFigures {
    let pages = count.pages.get().max(1);
    let on = page.number().get().min(pages);
    // The status bar counts the spaces and the breaks, by a ruling of the
    // owner of 2026-12-16 (`PROSE-FEAT-120`).
    let shown = count.characters_with_spaces;
    let characters = if shown.get() == 1 {
        ambre_commands::tr!("character")
    } else {
        ambre_commands::tr!("characters")
    };
    StatusFigures {
        words: words_label(count.words),
        characters: format!("{} {characters}", grouped(shown)),
        page: ambre_commands::trf!("page {} of {}", on, pages),
    }
}
