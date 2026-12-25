//! The references of a formula: their anchors, their parts, and their shift
//! when a cell is copied.

use std::fmt::Write as _;

use ambre_core::index::{Delta, Pos, Span};
use ambre_core::text_offset::Byte;

use crate::cellref::{self, Col, LAST_COL, LAST_ROW, Row};
use crate::formula::{Kind, Token, tokenize};

/// The reference one word spells, if it spells one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefPart {
    Cell {
        col: Anchored<Col>,
        row: Anchored<Row>,
    },
    /// A column alone, one end of `A:C`.
    Col(Anchored<Col>),
    /// A row alone, one end of `2:5`.
    Row(Anchored<Row>),
}

/// A position and whether a `$` anchors it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Anchored<A: ambre_core::index::Axis> {
    pos: Pos<A>,
    anchor: Anchor,
}

/// Whether a `$` anchors one part of a reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Anchor {
    Relative,
    Absolute,
}

impl Anchor {
    fn sign(self) -> &'static str {
        match self {
            Self::Relative => "",
            Self::Absolute => "$",
        }
    }
}

fn split_anchor(text: &str) -> (Anchor, &str) {
    match text.strip_prefix('$') {
        Some(rest) => (Anchor::Absolute, rest),
        None => (Anchor::Relative, text),
    }
}

pub(crate) fn parse_col(text: &str) -> Option<Anchored<Col>> {
    let (anchor, letters) = split_anchor(text);
    let pos = cellref::col_from_letters(letters)?;
    Some(Anchored { pos, anchor })
}

pub(crate) fn parse_row(text: &str) -> Option<Anchored<Row>> {
    let (anchor, digits) = split_anchor(text);
    let pos = cellref::row_from_number(digits)?;
    Some(Anchored { pos, anchor })
}

/// The cell reference `text` spells, such as `$B3`.
pub(crate) fn parse_cell(text: &str) -> Option<RefPart> {
    let (col_anchor, rest) = split_anchor(text);
    let split = rest.find(|c: char| !c.is_ascii_alphabetic())?;
    let (letters, digits) = rest.split_at(split);
    let col = parse_col(letters)?;
    let row = parse_row(digits)?;
    Some(RefPart::Cell {
        col: Anchored {
            pos: col.pos,
            anchor: col_anchor,
        },
        row,
    })
}

impl RefPart {
    /// The part moved by `rows` and `cols`, its anchored positions kept, or
    /// `None` when a moved position leaves the grid.
    fn shifted(self, rows: Delta<Row>, cols: Delta<Col>) -> Option<Self> {
        let col_of = |a: Anchored<Col>| -> Option<Anchored<Col>> {
            if a.anchor == Anchor::Absolute {
                return Some(a);
            }
            let pos = a.pos.checked_offset(cols)?;
            (pos <= LAST_COL).then_some(Anchored { pos, ..a })
        };
        let row_of = |a: Anchored<Row>| -> Option<Anchored<Row>> {
            if a.anchor == Anchor::Absolute {
                return Some(a);
            }
            let pos = a.pos.checked_offset(rows)?;
            (pos <= LAST_ROW).then_some(Anchored { pos, ..a })
        };
        Some(match self {
            Self::Cell { col, row } => Self::Cell {
                col: col_of(col)?,
                row: row_of(row)?,
            },
            Self::Col(col) => Self::Col(col_of(col)?),
            Self::Row(row) => Self::Row(row_of(row)?),
        })
    }

    /// The anchors, column then row, that follow the part's own.
    fn next_form(self) -> (Anchor, Anchor) {
        use Anchor::{Absolute, Relative};
        match self {
            Self::Cell { col, row } => match (col.anchor, row.anchor) {
                (Relative, Relative) => (Absolute, Absolute),
                (Absolute, Absolute) => (Relative, Absolute),
                (Relative, Absolute) => (Absolute, Relative),
                (Absolute, Relative) => (Relative, Relative),
            },
            Self::Col(Anchored { anchor, .. }) | Self::Row(Anchored { anchor, .. }) => match anchor
            {
                Relative => (Absolute, Absolute),
                Absolute => (Relative, Relative),
            },
        }
    }

    /// The part behind the anchors of `form`, column then row.
    fn anchored(self, form: (Anchor, Anchor)) -> Self {
        let on_col = |col: Anchored<Col>| Anchored {
            anchor: form.0,
            ..col
        };
        let on_row = |row: Anchored<Row>| Anchored {
            anchor: form.1,
            ..row
        };
        match self {
            Self::Cell { col, row } => Self::Cell {
                col: on_col(col),
                row: on_row(row),
            },
            Self::Col(col) => Self::Col(on_col(col)),
            Self::Row(row) => Self::Row(on_row(row)),
        }
    }

    /// The text of the part, its anchors included.
    pub(super) fn write(self, out: &mut String) {
        let mut letters = String::new();
        match self {
            Self::Cell { col, row } => {
                let _ = cellref::write_col_letters(&mut letters, col.pos);
                let _ = write!(
                    out,
                    "{}{letters}{}{}",
                    col.anchor.sign(),
                    row.anchor.sign(),
                    u64::from(row.pos.get()) + 1
                );
            }
            Self::Col(col) => {
                let _ = cellref::write_col_letters(&mut letters, col.pos);
                let _ = write!(out, "{}{letters}", col.anchor.sign());
            }
            Self::Row(row) => {
                let _ = write!(out, "{}{}", row.anchor.sign(), u64::from(row.pos.get()) + 1);
            }
        }
    }
}

/// The reference parts of `tokens`, by token index. A word followed by `(`
/// is a function, never a reference. A column or a row alone is a reference
/// only at one end of a `:` range. The other end is then of the same kind.
pub(crate) fn reference_parts(tokens: &[Token<'_>]) -> Vec<Option<RefPart>> {
    let mut parts: Vec<Option<RefPart>> = tokens
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let is_call = tokens.get(i + 1).is_some_and(|n| n.kind == Kind::Open);
            (t.kind == Kind::Word && !is_call)
                .then(|| parse_cell(t.text))
                .flatten()
        })
        .collect();
    for i in 1..tokens.len().saturating_sub(1) {
        let (Some(prev), Some(colon), Some(next)) =
            (tokens.get(i - 1), tokens.get(i), tokens.get(i + 1))
        else {
            continue;
        };
        if colon.kind != Kind::Op || colon.text != ":" {
            continue;
        }
        let line = |t: &Token<'_>| matches!(t.kind, Kind::Word | Kind::Number);
        if !line(prev) || !line(next) {
            continue;
        }
        if let (Some(a), Some(b)) = (parse_col(prev.text), parse_col(next.text)) {
            if let Some(slot) = parts.get_mut(i - 1) {
                *slot = Some(RefPart::Col(a));
            }
            if let Some(slot) = parts.get_mut(i + 1) {
                *slot = Some(RefPart::Col(b));
            }
        } else if let (Some(a), Some(b)) = (parse_row(prev.text), parse_row(next.text)) {
            if let Some(slot) = parts.get_mut(i - 1) {
                *slot = Some(RefPart::Row(a));
            }
            if let Some(slot) = parts.get_mut(i + 1) {
                *slot = Some(RefPart::Row(b));
            }
        }
    }
    parts
}

/// The text of the shared formula `master` as the cell `rows` below and
/// `cols` right of its master cell computes it (ECMA-376 part 1, 18.3.1.40).
/// A reference moved off the grid reads `#REF!`, as Excel reads it. A text
/// that does not lex is returned as it is.
#[must_use]
pub fn shift(master: &str, rows: Delta<Row>, cols: Delta<Col>) -> String {
    let Some(tokens) = tokenize(master) else {
        return master.to_owned();
    };
    let parts = reference_parts(&tokens);
    let mut out = String::with_capacity(master.len());
    for (token, part) in tokens.iter().zip(parts) {
        match part {
            Some(part) => match part.shifted(rows, cols) {
                Some(moved) => moved.write(&mut out),
                None => out.push_str("#REF!"),
            },
            None => out.push_str(token.text),
        }
    }
    out
}

/// Turn the references `selection` touches in the typed `formula` to the next
/// of the four forms: `A1`, `$A$1`, `A$1`, `$A1`, then `A1` again. A line
/// alone, one end of `A:C`, has two.
///
/// Each reference takes the form that follows the first one's, so a sweep
/// over several leaves them alike. A caret comes back at the end of its
/// reference. A sweep comes back over the references it touched, so the next
/// call turns the same ones. `None` for a text that is no formula, a
/// text that does not lex, and a place with no reference.
#[must_use]
pub fn cycle_anchors(formula: &str, selection: Span<Byte>) -> Option<(String, Span<Byte>)> {
    let tokens = tokenize(formula.strip_prefix('=')?)?;
    let parts = reference_parts(&tokens);
    let (from, to) = (selection.start.to_usize(), selection.end.to_usize());
    let mut out = String::with_capacity(formula.len() + 4);
    out.push('=');
    let mut read = 1;
    // A caret on the sheet prefix is on the reference after it.
    let mut start = read;
    let mut form = None;
    let mut first = 0;
    let mut last = 0;
    for (token, part) in tokens.iter().zip(parts) {
        let end = read + token.text.len();
        match part {
            Some(part) if start <= to && from <= end => {
                let next = *form.get_or_insert_with(|| {
                    first = out.len();
                    part.next_form()
                });
                part.anchored(next).write(&mut out);
                last = out.len();
            }
            _ => out.push_str(token.text),
        }
        read = end;
        if token.kind != Kind::Sheet {
            start = read;
        }
    }
    form?;
    let first = if selection.is_empty() { last } else { first };
    Some((out, Span::from_usize_range(first..last)))
}
