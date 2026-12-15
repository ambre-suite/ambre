//! The style marks of a draft (the Murmure composer spec).
//!
//! A Markdown marker becomes its mark the moment it closes, and its chars
//! leave the draft (`MURMURE-197`). A marker typed in code stays text
//! (`MURMURE-198`). A chord puts a style on the selection, or takes it off
//! (`MURMURE-431`). The marks follow the text through each edit, as the
//! mentions do (`MURMURE-553`).

use crate::message::{StyleMark, TextStyle};
use ambre_commands::{KeyBinding, KeyChar};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Byte, Char, byte_to_char, char_len};
use ambre_core::{Point, Px, View};

use crate::Region;
use crate::logic::style::linkable;

/// The chord of each style, the one Prose binds to the same mark
/// (`MURMURE-431`).
pub const MARK_CHORDS: [(KeyBinding, TextStyle); 4] = [
    (KeyBinding::primary(KeyChar::B), TextStyle::Bold),
    (KeyBinding::primary(KeyChar::I), TextStyle::Italic),
    (KeyBinding::primary_shift(KeyChar::X), TextStyle::Strike),
    (KeyBinding::primary(KeyChar::E), TextStyle::Code),
];

/// The controls of the format bar, in the order Prose shows the same marks,
/// each with the title Prose gives its mark (`MURMURE-432`).
pub const MARK_BAR: [(TextStyle, ambre_commands::TitleWords); 4] = [
    (TextStyle::Bold, ambre_commands::words!("Bold", "Gras")),
    (
        TextStyle::Italic,
        ambre_commands::words!("Italic", "Italique"),
    ),
    (
        TextStyle::Strike,
        ambre_commands::words!("Strikethrough", "Barr\u{e9}"),
    ),
    (
        TextStyle::Code,
        ambre_commands::words!("Inline code", "Code en ligne"),
    ),
];

/// How much of a selection a style covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    Whole,
    Part,
    None,
}

/// What the page draws of the format bar: each control's style and cover
/// of the selection, hung over the caret (`MURMURE-432`).
#[derive(Debug, Clone, PartialEq)]
pub struct MarkBar {
    pub controls: Vec<(TextStyle, Cover)>,
    /// The top-left of the caret, in pixels of the region's canvas.
    pub at: Point<Px<View>>,
    /// The region the bar hangs over.
    pub region: Region,
}

/// How much of the chars `range` the runs of `style` in `styles` cover.
pub fn cover(styles: &[StyleMark], style: &TextStyle, range: Span<Char>) -> Cover {
    let runs = crate::logic::style::normalized(styles);
    let mut runs = runs.iter().filter(|run| run.style == *style);
    if runs
        .clone()
        .any(|run| run.range.start <= range.start && range.end <= run.range.end)
    {
        Cover::Whole
    } else if runs.any(|run| run.range.start < range.end && range.start < run.range.end) {
        Cover::Part
    } else {
        Cover::None
    }
}

/// The style of a chord, `None` for a chord no style takes.
pub fn chord_style(chord: KeyBinding) -> Option<TextStyle> {
    MARK_CHORDS
        .iter()
        .find(|(bound, _)| *bound == chord)
        .map(|(_, style)| style.clone())
}

/// The chars a key closes a marker with. Only such a key asks for a look.
pub fn closes(text: &str) -> bool {
    matches!(text, "*" | "_" | "`" | ")")
}

/// A marker the caret just closed: the bytes it spans, open marker to close
/// marker, and the text between them, which takes the style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closed {
    pub span: Span<Byte>,
    /// The bytes of the text that stays, inside `span`.
    pub inner: Span<Byte>,
    pub style: TextStyle,
}

/// A draft once the markers of a [`Closed`] leave it, in two steps. Named
/// fields, so the two drafts never swap at a read.
///
/// `Debug` prints the length of each draft alone: a draft is plaintext a
/// member typed.
#[derive(Clone, PartialEq, Eq)]
pub struct Unmarked {
    /// The draft with the close marker gone alone.
    pub between: String,
    /// The draft with both markers gone.
    pub after: String,
}

impl std::fmt::Debug for Unmarked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Unmarked")
            .field("between", &Len::<Byte>::of(self.between.len()))
            .field("after", &Len::<Byte>::of(self.after.len()))
            .finish()
    }
}

impl Closed {
    /// The draft once the markers leave it, and the one between, with the
    /// close marker gone alone. The marks follow the two in turn, so a
    /// mention between the markers stays whole.
    pub fn apply(&self, text: &str) -> Unmarked {
        let (span, inner) = (self.span.to_usize_range(), self.inner.to_usize_range());
        let between = format!("{}{}", &text[..inner.end], &text[span.end..]);
        let after = format!(
            "{}{}{}",
            &text[..span.start],
            &text[inner],
            &text[span.end..]
        );
        Unmarked { between, after }
    }

    /// The chars of the text that stays, once the markers left.
    pub fn range(&self, text: &str) -> Span<Char> {
        let start = byte_to_char(text, self.span.start);
        Span::<Char>::from_len(start, char_len(&text[self.inner.to_usize_range()]))
    }
}

/// Whether `inner` may sit between two markers: some text, and no blank at
/// either end.
fn holds(inner: &str) -> bool {
    !inner.is_empty()
        && !inner.starts_with(char::is_whitespace)
        && !inner.ends_with(char::is_whitespace)
}

/// The marker the text before the byte `caret` closes, on its own line, or
/// `None`. `code` lists the chars inline code covers: a marker in it stays
/// text (`MURMURE-198`).
///
/// `**text**` is bold, `_text_` italic, `` `text` `` inline code, and
/// `[text](address)` a link to an `http` or `https` address.
pub fn closed(text: &str, caret: Pos<Byte>, code: &[Span<Char>]) -> Option<Closed> {
    let before = text.get(..caret.to_usize())?;
    if let Some(block) = code_block(before) {
        return outside(text, block, code);
    }
    let line_start = before.rfind('\n').map_or(0, |at| at + 1);
    let line = &before[line_start..];
    let found = bold(line)
        .or_else(|| italic(line))
        .or_else(|| inline_code(line))
        .or_else(|| link(line))?;
    let shift = |span: Span<Byte>| {
        let by = Len::<Byte>::of(line_start);
        Span::<Byte>::new(span.start + by, span.end + by)
    };
    let closed = Closed {
        span: shift(found.span),
        inner: shift(found.inner),
        style: found.style,
    };
    outside(text, closed, code)
}

/// The block marker of the line a line break just ended, the last break
/// before the byte `caret`, or `None` (`MURMURE-563`). Text typed after the
/// break in the same frame leaves it found. `code` is as for [`closed`].
pub fn closed_by_break(text: &str, caret: Pos<Byte>, code: &[Span<Char>]) -> Option<Closed> {
    let end = text.get(..caret.to_usize())?.rfind('\n')? + 1;
    let line_start = text[..end - 1].rfind('\n').map_or(0, |at| at + 1);
    let line = Span::<Byte>::from_usize_range(line_start..end);
    outside(text, line_marker(text, line)?, code)
}

/// The block marker of the last line of `text`, closed by the send of the
/// draft, or `None` (`MURMURE-563`). `code` is as for [`closed`].
pub fn closed_at_send(text: &str, code: &[Span<Char>]) -> Option<Closed> {
    let line_start = text.rfind('\n').map_or(0, |at| at + 1);
    let line = Span::<Byte>::from_usize_range(line_start..text.len());
    outside(text, line_marker(text, line)?, code)
}

/// `closed`, unless a marker of it touches code (`MURMURE-198`).
fn outside(text: &str, closed: Closed, code: &[Span<Char>]) -> Option<Closed> {
    let first = byte_to_char(text, closed.span.start);
    let last = byte_to_char(text, closed.span.end)
        .prev()
        .unwrap_or(Pos::<Char>::ZERO);
    let in_code = code.iter().any(|run| {
        run.contains(first) || run.contains(last) || (first < run.start && run.end <= last)
    });
    (!in_code).then_some(closed)
}

/// The marker of a quote, `> `, or of a list item, `- `, that opens a line
/// of `text`. The bytes `line` hold the line, its line break included.
/// The mark takes the line, and the line must hold some text.
fn line_marker(text: &str, span: Span<Byte>) -> Option<Closed> {
    let (start, end) = (span.start.to_usize(), span.end.to_usize());
    let line = text.get(start..end)?;
    // A fence a line above still opens a code block, since a closed one
    // took its fences out: the line is code.
    if text[..start].lines().any(|above| above.starts_with(FENCE)) {
        return None;
    }
    let style = if line.starts_with(QUOTE_MARKER) {
        TextStyle::Quote
    } else if line.starts_with(LIST_MARKER) {
        TextStyle::List
    } else {
        return None;
    };
    let inner = start + QUOTE_MARKER.len()..end;
    (!text[inner.clone()].trim().is_empty()).then_some(Closed {
        span,
        inner: Span::<Byte>::from_usize_range(inner),
        style,
    })
}

/// The marker of a quote at the start of a line.
const QUOTE_MARKER: &str = "> ";
/// The marker of a list item at the start of a line, as long as a quote's.
const LIST_MARKER: &str = "- ";
/// The fence of a code block.
const FENCE: &str = "```";

/// A code block closing `before`: a fence at the start of a line, the code,
/// then the fence typed last. A line break just inside a fence leaves with
/// it, and the code must hold some text.
fn code_block(before: &str) -> Option<Closed> {
    let open_end = before.strip_suffix(FENCE)?;
    if open_end.ends_with('`') {
        return None;
    }
    let open = open_end.rfind(FENCE)?;
    let at_line_start = open == 0 || open_end[..open].ends_with('\n');
    let mut inner = open + FENCE.len()..open_end.len();
    if open_end[inner.clone()].starts_with('\n') {
        inner.start += 1;
    }
    if inner.start < inner.end && open_end[inner.clone()].ends_with('\n') {
        inner.end -= 1;
    }
    let code = &open_end[inner.clone()];
    (at_line_start && !code.trim().is_empty() && !code.starts_with('`')).then_some(Closed {
        span: Span::<Byte>::from_usize_range(open..before.len()),
        inner: Span::<Byte>::from_usize_range(inner),
        style: TextStyle::CodeBlock,
    })
}

/// `**text**` closing `line`.
fn bold(line: &str) -> Option<Closed> {
    let open_end = line.strip_suffix("**")?;
    let open = open_end.rfind("**")?;
    let inner = open + 2..open_end.len();
    holds(&line[inner.clone()]).then_some(Closed {
        span: Span::<Byte>::from_usize_range(open..line.len()),
        inner: Span::<Byte>::from_usize_range(inner),
        style: TextStyle::Bold,
    })
}

/// `_text_` closing `line`, its open marker at a word's start, so a
/// `snake_case_name` stays text.
fn italic(line: &str) -> Option<Closed> {
    let open_end = line.strip_suffix('_')?;
    let open = open_end.rfind('_')?;
    let starts = line[..open]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_alphanumeric() && c != '_');
    let inner = open + 1..open_end.len();
    (starts && holds(&line[inner.clone()])).then_some(Closed {
        span: Span::<Byte>::from_usize_range(open..line.len()),
        inner: Span::<Byte>::from_usize_range(inner),
        style: TextStyle::Italic,
    })
}

/// `` `text` `` closing `line`. Three backticks open a block, which this
/// story leaves to text.
fn inline_code(line: &str) -> Option<Closed> {
    let open_end = line.strip_suffix('`')?;
    let open = open_end.rfind('`')?;
    let inner = open + 1..open_end.len();
    let text = &line[inner.clone()];
    (!text.trim().is_empty() && !line[..open].ends_with('`')).then_some(Closed {
        span: Span::<Byte>::from_usize_range(open..line.len()),
        inner: Span::<Byte>::from_usize_range(inner),
        style: TextStyle::Code,
    })
}

/// `[text](address)` closing `line`, with an address a link may hold
/// (`MURMURE-561`).
fn link(line: &str) -> Option<Closed> {
    let open_end = line.strip_suffix(')')?;
    let middle = open_end.rfind("](")?;
    let address = &open_end[middle + 2..];
    let open = open_end[..middle].rfind('[')?;
    let inner = open + 1..middle;
    let text = &line[inner.clone()];
    let address = ambre_core::LinkUrl::from(address);
    (holds(text) && !text.contains(']') && linkable(&address)).then(|| Closed {
        span: Span::<Byte>::from_usize_range(open..line.len()),
        inner: Span::<Byte>::from_usize_range(inner),
        style: TextStyle::Link(address),
    })
}

/// The text of a draft before an edit, and after it. A pair of names, so
/// the two texts never swap at a call.
///
/// `Debug` prints the length of each text alone: a draft is plaintext a
/// member typed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DraftEdit<'a> {
    /// The text before the edit.
    pub before: &'a str,
    /// The text after the edit.
    pub after: &'a str,
}

impl std::fmt::Debug for DraftEdit<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DraftEdit")
            .field("before", &Len::<Byte>::of(self.before.len()))
            .field("after", &Len::<Byte>::of(self.after.len()))
            .finish()
    }
}

/// Where an edit falls, in chars: the common head, and the end of the
/// change in the text before and in the text after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Changed {
    pub head: Pos<Char>,
    pub before_end: Pos<Char>,
    pub after_end: Pos<Char>,
}

/// Where `edit` falls.
pub(crate) fn change(edit: DraftEdit<'_>) -> Changed {
    let (old, new): (Vec<char>, Vec<char>) =
        (edit.before.chars().collect(), edit.after.chars().collect());
    let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let room = old.len().min(new.len()) - head;
    let tail = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    Changed {
        head: Pos::<Char>::from_usize(head),
        before_end: Pos::<Char>::from_usize(old.len() - tail),
        after_end: Pos::<Char>::from_usize(new.len() - tail),
    }
}

/// The styles of the text before `edit` once it made the text after. A run
/// grows or shrinks with an edit inside it, and loses the chars an edit took
/// from its ends. Text typed at either end stays out of it.
pub fn kept_styles(edit: DraftEdit<'_>, styles: &[StyleMark]) -> Vec<StyleMark> {
    let Changed {
        head,
        before_end,
        after_end,
    } = change(edit);
    let shifted = |at: Pos<Char>| at + (after_end - before_end);
    styles
        .iter()
        .filter_map(|mark| {
            let (start, end) = (mark.range.start, mark.range.end);
            let start = if start < head {
                start
            } else if start >= before_end {
                shifted(start)
            } else {
                after_end
            };
            let end = if end <= head {
                end
            } else if end >= before_end {
                shifted(end)
            } else {
                head
            };
            (start < end).then(|| StyleMark {
                style: mark.style.clone(),
                range: Span::<Char>::new(start, end),
            })
        })
        .collect()
}

/// `styles` with `style` put on `range`, or taken off it when it already
/// covers every char of it (`MURMURE-431`). An empty range changes nothing.
pub fn toggled(styles: &[StyleMark], style: &TextStyle, range: Span<Char>) -> Vec<StyleMark> {
    if range.is_empty() {
        return styles.to_vec();
    }
    let runs = crate::logic::style::normalized(styles);
    if cover(&runs, style, range) != Cover::Whole {
        let mut added = runs;
        added.push(StyleMark {
            style: style.clone(),
            range,
        });
        return crate::logic::style::normalized(&added);
    }
    let mut kept = Vec::with_capacity(runs.len() + 1);
    for run in runs {
        if run.style != *style || run.range.end <= range.start || range.end <= run.range.start {
            kept.push(run);
            continue;
        }
        let parts = [
            Span::<Char>::new(run.range.start, range.start),
            Span::<Char>::new(range.end, run.range.end),
        ];
        for part in parts {
            if !part.is_empty() {
                kept.push(StyleMark {
                    style: run.style.clone(),
                    range: part,
                });
            }
        }
    }
    crate::logic::style::normalized(&kept)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "markers_tests.rs"]
mod tests;
