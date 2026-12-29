//! The references of a formula a person is typing: where each one stands, and
//! where a new one may stand.

use ambre_core::index::{Axis, Pos, Span};
use ambre_core::text_offset::Byte;

use crate::formula::{Kind, Token, reference_parts, tokenize_start};

/// One reference of a typed formula, by the bytes it covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypedRef {
    /// The sheet before the cells, its `!` included. Empty for a reference to
    /// the sheet of the formula.
    pub sheet: Span<Byte>,
    /// The cells: `A1`, `A1:B2`, `A:C` or `2:5`, with their `$` marks.
    pub cells: Span<Byte>,
}

impl TypedRef {
    /// The whole reference, the sheet included.
    #[must_use]
    pub fn whole(self) -> Span<Byte> {
        Span::new(self.sheet.start, self.cells.end)
    }
}

/// The references of `formula`, in their order. A text that is no formula has
/// none. An open string or an open bracket ends the reading: the references
/// before it are found, and none after.
#[must_use]
pub fn typed_references(formula: &str) -> Vec<TypedRef> {
    let Some(body) = formula.strip_prefix('=') else {
        return Vec::new();
    };
    let (tokens, _) = tokenize_start(body);
    let parts = reference_parts(&tokens);
    let mut found: Vec<TypedRef> = Vec::new();
    let mut at = 1;
    // Where the sheet of the next cells starts, and whether the token before
    // is the `:` of a range that `found` ends on.
    let mut sheet = None;
    let mut joins = false;
    for (i, token) in tokens.iter().enumerate() {
        let start = at;
        at += token.text.len();
        if parts.get(i).copied().flatten().is_some() {
            let cells = Span::<Byte>::from_usize_range(start..at);
            match found.last_mut().filter(|_| joins) {
                Some(open) => open.cells.end = cells.end,
                None => found.push(TypedRef {
                    sheet: Span::<Byte>::from_usize_range(sheet.unwrap_or(start)..start),
                    cells,
                }),
            }
        }
        // A `:` right after one cell, with the other end right after it.
        joins = token.kind == Kind::Op
            && token.text == ":"
            && found
                .last()
                .is_some_and(|open| open.cells.end.to_usize() == start);
        sheet = (token.kind == Kind::Sheet).then_some(start);
    }
    found
}

/// The bytes a reference picked on the grid replaces while `held` is
/// selected in the typed `formula`, or `None` where none may stand.
///
/// A reference may stand after the sign, an opening parenthesis, a separator
/// or an operator. It never stands against the word that follows, nor inside
/// a string.
#[must_use]
pub fn reference_place(formula: &str, held: Span<Byte>) -> Option<Span<Byte>> {
    let before = formula.get(..held.start.to_usize())?.strip_prefix('=')?;
    let after = formula.get(held.end.to_usize()..)?;
    let (tokens, rest) = tokenize_start(before);
    if !rest.is_empty() {
        return None;
    }
    let last = tokens.iter().rfind(|t| t.kind != Kind::Space);
    let opens = last.is_none_or(may_come_before);
    let apart =
        after.trim_start().chars().next().is_none_or(|c| {
            !(c.is_alphanumeric() || matches!(c, '_' | '$' | '\'' | '"' | '(' | '#'))
        });
    (opens && apart).then_some(held)
}

/// Whether a reference may follow `token`.
fn may_come_before(token: &Token<'_>) -> bool {
    match token.kind {
        Kind::Open | Kind::Comma => true,
        // `#` and `%` close what they follow.
        Kind::Op => !matches!(token.text, "#" | "%" | "!" | ")"),
        _ => false,
    }
}

/// The arguments of a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Argument {}

impl Axis for Argument {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Argument");
}

/// The call the caret at `caret` stands in, or `None` outside every call: the
/// name of its function, and the argument at the caret. A parenthesis with no
/// name before it belongs to the call around it.
#[must_use]
pub fn open_call(formula: &str, caret: Pos<Byte>) -> Option<(&str, Pos<Argument>)> {
    let before = formula.get(..caret.to_usize())?.strip_prefix('=')?;
    let (tokens, _) = tokenize_start(before);
    let mut open: Vec<(&str, Pos<Argument>)> = Vec::new();
    let mut last = None;
    for token in &tokens {
        match token.kind {
            Kind::Open => {
                let name = last
                    .filter(|t: &&Token<'_>| t.kind == Kind::Word)
                    .map_or("", |t| t.text);
                open.push((name, Pos::ZERO));
            }
            Kind::Close => {
                open.pop();
            }
            Kind::Comma => {
                if let Some((_, argument)) = open.last_mut() {
                    *argument = argument.next();
                }
            }
            _ => {}
        }
        last = Some(token);
    }
    open.into_iter().rfind(|(name, _)| !name.is_empty())
}
