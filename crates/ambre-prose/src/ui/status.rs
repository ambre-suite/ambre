//! The figures the status bar shows: the words, the characters and the page
//! (`features/ambre-spec-prose-word-count.md section 4`).

use crate::message::{Page, WordCount};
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
fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mark = ambre_commands::tr!(",", "\u{202f}");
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

/// The figures `count` reads as, with the reader on `page`: the first page
/// the canvas shows, the first page while none is laid out.
///
/// Prose hands labels to the slot every application shares, and builds no bar
/// of its own (`PROSE-FEAT-123`). The host renders them in that slot.
#[must_use]
pub fn status_figures(count: &WordCount, page: Pos<Page>) -> StatusFigures {
    let plural = |n: u32, one: &str, many: &str| {
        format!("{} {}", grouped(n), if n == 1 { one } else { many })
    };
    let pages = count.pages.get().max(1);
    let on = page.number().get().min(pages);
    StatusFigures {
        words: plural(
            count.words.get(),
            ambre_commands::tr!("word", "mot"),
            ambre_commands::tr!("words", "mots"),
        ),
        // The status bar counts the spaces and the breaks, by a ruling of
        // the owner of 2026-12-16 (`PROSE-FEAT-120`).
        characters: plural(
            count.characters_with_spaces.get(),
            ambre_commands::tr!("character", "caract\u{e8}re"),
            ambre_commands::tr!("characters", "caract\u{e8}res"),
        ),
        page: ambre_commands::trf!("page {} of {}", "page {} sur {}", on, pages),
    }
}
