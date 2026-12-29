//! The tokens of a formula: names, numbers, strings, references and errors.

/// The kind of one token of a formula.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A string literal, quotes included.
    Str,
    /// A sheet prefix, its `!` included: `Sheet1!` or `'My Sheet'!`.
    Sheet,
    /// An error literal, such as `#REF!`.
    Error,
    Number,
    /// A run of name characters: a reference, a name, a function, a boolean.
    Word,
    /// A bracketed run: a structured reference or an external workbook.
    Bracket,
    /// An array constant, braces included.
    Brace,
    Open,
    Close,
    Comma,
    Space,
    /// Any other operator character.
    Op,
}

/// One token: its kind and the text it covers.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Token<'a> {
    pub(crate) kind: Kind,
    pub(crate) text: &'a str,
}

/// Whether `c` continues a word: a letter, a digit, or one of `_ . $ \ ?`.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.' | '$' | '\\' | '?')
}

/// The tokens of `text`, or `None` for a text no formula lexes: an open
/// string, an open bracket.
pub(crate) fn tokenize(text: &str) -> Option<Vec<Token<'_>>> {
    let (tokens, rest) = tokenize_start(text);
    rest.is_empty().then_some(tokens)
}

/// The tokens at the start of `text`, and the rest that does not lex. That
/// rest is the open string or bracket a person is still typing.
pub(crate) fn tokenize_start(text: &str) -> (Vec<Token<'_>>, &str) {
    let mut tokens = Vec::new();
    let mut rest = text;
    while let Some((token, tail)) = first_token(rest) {
        tokens.push(token);
        rest = tail;
    }
    (tokens, rest)
}

/// The first token of `rest` and what follows it. `None` for an empty text
/// and for one that opens on no token.
fn first_token(rest: &str) -> Option<(Token<'_>, &str)> {
    let c = rest.chars().next()?;
    let (kind, len) = match c {
        '"' => (Kind::Str, quoted_len(rest, '"')?),
        '\'' => {
            let len = quoted_len(rest, '\'')?;
            if rest.get(len..)?.starts_with('!') {
                (Kind::Sheet, len + 1)
            } else {
                return None;
            }
        }
        '#' => error_len(rest).map_or((Kind::Op, 1), |len| (Kind::Error, len)),
        '[' => (Kind::Bracket, bracket_len(rest, '[', ']')?),
        '{' => (Kind::Brace, bracket_len(rest, '{', '}')?),
        '(' => (Kind::Open, 1),
        ')' => (Kind::Close, 1),
        ',' => (Kind::Comma, 1),
        c if c.is_whitespace() => (
            Kind::Space,
            rest.find(|ch: char| !ch.is_whitespace())
                .unwrap_or(rest.len()),
        ),
        c if c.is_ascii_digit() || (c == '.' && next_is_digit(rest)) => {
            (Kind::Number, number_len(rest))
        }
        c if is_word_char(c) => {
            let len = rest
                .find(|ch: char| !is_word_char(ch))
                .unwrap_or(rest.len());
            if rest.get(len..)?.starts_with('!') {
                (Kind::Sheet, len + 1)
            } else {
                (Kind::Word, len)
            }
        }
        c => (Kind::Op, c.len_utf8()),
    };
    let (head, tail) = rest.split_at(len);
    Some((Token { kind, text: head }, tail))
}

fn next_is_digit(text: &str) -> bool {
    text.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
}

/// The length of the quoted run at the start of `text`, a doubled quote
/// standing for one.
fn quoted_len(text: &str, quote: char) -> Option<usize> {
    let mut chars = text.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        if c == quote {
            if chars.peek().is_some_and(|&(_, n)| n == quote) {
                chars.next();
            } else {
                return Some(at + c.len_utf8());
            }
        }
    }
    None
}

/// The length of the balanced bracket run at the start of `text`.
fn bracket_len(text: &str, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_string = false;
    for (at, c) in text.char_indices() {
        match c {
            '"' => in_string = !in_string,
            c if in_string || (c != open && c != close) => {}
            c if c == open => depth += 1,
            _ => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at + 1);
                }
            }
        }
    }
    None
}

/// The length of the error literal at the start of `text`, if one is there.
fn error_len(text: &str) -> Option<usize> {
    crate::model::ErrorValue::ALL
        .iter()
        .map(|e| e.code())
        .chain(["#CIRCULAR!"])
        .find(|code| {
            text.get(..code.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(code))
        })
        .map(str::len)
}

/// The length of the number at the start of `text`: digits, a point, and an
/// exponent.
fn number_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut at = bytes
        .iter()
        .take_while(|b| b.is_ascii_digit() || **b == b'.')
        .count();
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'+' | b'-')));
        let digits = bytes
            .iter()
            .skip(at + 1 + sign)
            .take_while(|b| b.is_ascii_digit())
            .count();
        if digits > 0 {
            at += 1 + sign + digits;
        }
    }
    at
}
