//! What a screen reader hears of the composer (the Murmure composer spec).
//!
//! The draft is drawn on the canvas and the pipe holds no text, so a screen
//! reader hears the keys and nothing of the draft. After each frame, the
//! composer says what its last key did, through the polite live region
//! (`MURMURE-571` to `MURMURE-574`).

use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Byte, Char};

use crate::ui::markers::DraftEdit;

/// The longest text one announcement carries. A long draft is said by its
/// start, as a Prose block is.
const TEXT_LIMIT: Len<Char> = Len::<Char>::new(200);

/// What the last key of a frame asks the composer to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    /// A move by a char: the char after the caret.
    Char,
    /// A move by a word: the word after the caret.
    Word,
    /// A move by a line, or to its start or end: the line of the caret.
    Line,
    /// A delete: the text it took.
    Removed,
    /// The whole draft, as the field takes the focus or a history step lands.
    Draft,
}

/// Where the caret of a draft stands once a key landed, in bytes of the
/// text after the key. Three names, so the selection and the line drawn
/// never swap at a call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CaretAt {
    /// The caret, `None` with no caret.
    pub caret: Option<Pos<Byte>>,
    /// The selection, `None` with none.
    pub selection: Option<Span<Byte>>,
    /// The line the layout draws around the caret, `None` with no layout.
    pub drawn: Option<Span<Byte>>,
}

/// What a screen reader hears of the draft once the key that asked for
/// `say` made `edit`. `at` places the caret in the text after it. A move
/// that leaves a selection says the text selected.
pub fn said(say: Say, edit: DraftEdit<'_>, at: CaretAt) -> Option<String> {
    let CaretAt {
        caret,
        selection,
        drawn,
    } = at;
    let text = edit.after;
    let moved = matches!(say, Say::Char | Say::Word | Say::Line);
    if moved && let Some(selected) = selection.and_then(|range| text.get(range.to_usize_range())) {
        return Some(ambre_commands::trf!(
            "{text}, selected",
            text = clipped(selected)
        ));
    }
    let after = caret.and_then(|at| text.get(at.to_usize()..));
    match say {
        Say::Char => after.map(|rest| char_name(rest.chars().next())),
        Say::Word => after.map(|rest| {
            let word = rest.split(char::is_whitespace).next().unwrap_or_default();
            if word.is_empty() {
                char_name(rest.chars().next())
            } else {
                clipped(word)
            }
        }),
        // The line drawn, a wrapped one on a narrow screen. With no layout
        // to read, the line between two breaks.
        Say::Line => drawn
            .and_then(|range| text.get(range.to_usize_range()))
            .or_else(|| caret.and_then(|at| line_at(text, at)))
            .map(spoken),
        Say::Removed => removed(edit).map(|gone| {
            let mut chars = gone.chars();
            match (chars.next(), chars.next()) {
                (Some(one), None) => char_name(Some(one)),
                _ => clipped(gone),
            }
        }),
        Say::Draft => Some(spoken(text)),
    }
}

/// The logical line of `text` that holds the byte `at`.
fn line_at(text: &str, at: Pos<Byte>) -> Option<&str> {
    let at = at.to_usize();
    let start = text.get(..at)?.rfind('\n').map_or(0, |n| n + 1);
    let end = text.get(at..)?.find('\n').map_or(text.len(), |n| at + n);
    text.get(start..end)
}

/// The chars a delete took from the draft in `edit`. `None` unless the edit
/// took one run of chars out and typed none.
fn removed<'a>(edit: DraftEdit<'a>) -> Option<&'a str> {
    let DraftEdit { before, after } = edit;
    if after.len() >= before.len() {
        return None;
    }
    let prefix: usize = before
        .chars()
        .zip(after.chars())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let (rest_before, rest_after) = (before.get(prefix..)?, after.get(prefix..)?);
    let suffix: usize = rest_before
        .chars()
        .rev()
        .zip(rest_after.chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let gone = rest_before.get(..rest_before.len() - suffix)?;
    (rest_after.len() == suffix && !gone.is_empty()).then_some(gone)
}

/// A text as said: its start, or `blank` when it holds only spaces.
fn spoken(text: &str) -> String {
    if text.trim().is_empty() {
        "blank".to_owned()
    } else {
        clipped(text.trim())
    }
}

/// The start of `text`, at most `TEXT_LIMIT` chars.
fn clipped(text: &str) -> String {
    text.chars().take(TEXT_LIMIT.to_usize()).collect()
}

/// A char as a screen reader names it, `blank` past the end.
fn char_name(c: Option<char>) -> String {
    match c {
        None => ambre_commands::tr!("blank").to_owned(),
        Some(' ') => ambre_commands::tr!("space").to_owned(),
        Some('\n') => ambre_commands::tr!("new line").to_owned(),
        Some('\t') => ambre_commands::tr!("tab").to_owned(),
        Some(c) => c.to_string(),
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "read_aloud_tests.rs"]
mod tests;
