//! The typographic form a typed character takes, by the language of the
//! document (`features/ambre-spec-prose-typographic-punctuation.md section 3`).
//!
//! Everything here reads the text before the caret and nothing else. So the
//! choice is the same whoever types, and a test needs no document.

use crate::message::{BlockId, DocChar, Typeset};
use ambre_core::index::{Len, Pos};
use ambre_core::lang::LangTag;
use ambre_core::{Byte, Validated};

/// The no-break space, inside the French quotes and before the colon.
const WIDE: char = '\u{a0}';
/// The narrow no-break space, before `;`, `!` and `?`.
const NARROW: char = '\u{202f}';

/// The languages whose typed punctuation takes a form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typography {
    English,
    French,
}

/// A typed character that may take a form, or that settles the one before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    DoubleQuote,
    SingleQuote,
    OpeningGuillemet,
    ClosingGuillemet,
    Semicolon,
    Exclamation,
    Question,
    Colon,
    Space,
    /// A no-break space the writer typed, of either width.
    NoBreakSpace,
}

/// The text before the caret. It is the user's, so it has no `Debug`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Before<'a>(&'a str);

/// What replaces the end of a text: the characters of the form, from the byte
/// where the text stops being kept.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Form {
    from: Pos<Byte>,
    text: &'static str,
}

/// What the next character is typed after.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Left {
    /// The start of the paragraph.
    Start,
    Space,
    NoBreakSpace,
    /// A word that is an address of the web or of a mailbox.
    Address,
    Digit,
    /// An opening bracket, or a slash.
    Opener,
    Dash,
    /// One of `:`, `;`, `!` and `?`.
    Mark,
    OpeningGuillemet,
    OpeningDouble,
    OpeningSingle,
    /// The curly apostrophe, which closes a single quote too.
    Apostrophe,
    /// Any other character.
    Word,
}

/// The quote a text leaves open.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OpenQuote {
    /// None.
    Closed,
    /// A quote with a form of its own.
    Formed,
    /// A straight quote the writer kept.
    Straight,
}

impl Key {
    /// The key that types `c`, `None` for a character that settles no form.
    pub(crate) fn of(c: char) -> Option<Self> {
        Some(match c {
            '"' => Self::DoubleQuote,
            '\'' => Self::SingleQuote,
            '\u{ab}' => Self::OpeningGuillemet,
            '\u{bb}' => Self::ClosingGuillemet,
            ';' => Self::Semicolon,
            '!' => Self::Exclamation,
            '?' => Self::Question,
            ':' => Self::Colon,
            ' ' => Self::Space,
            WIDE | NARROW => Self::NoBreakSpace,
            _ => return None,
        })
    }
}

impl Typography {
    /// The forms of the language `tag` names, by its primary subtag. Any
    /// other language has none, and keeps what was typed.
    #[must_use]
    pub fn of_language(tag: &Validated<LangTag>) -> Option<Self> {
        match ambre_core::lang::primary_subtag(tag).as_str() {
            "en" => Some(Self::English),
            "fr" => Some(Self::French),
            _ => None,
        }
    }

    /// The form of `key`, typed after `before`. `None` leaves it as typed.
    pub(crate) fn form(self, before: Before<'_>, key: Key) -> Option<Form> {
        match (key, self) {
            (Key::SingleQuote, _) => self.single(before),
            (Key::DoubleQuote, _) => self.double(before),
            (_, Self::English) => None,
            (Key::OpeningGuillemet, _) => Some(before.opening()),
            (Key::ClosingGuillemet, _) => before.closing(key),
            (Key::Semicolon, _) => before.narrowed().map(|word| word.then("\u{202f};")),
            (Key::Exclamation, _) => before.narrowed().map(|word| word.then("\u{202f}!")),
            (Key::Question, _) => before.narrowed().map(|word| word.then("\u{202f}?")),
            // Without a space before it, a colon waits for what follows: it
            // may open an address or stand in a time.
            (Key::Colon, _) => {
                let word = before.unspaced();
                let after = !matches!(word.left(), Left::Start | Left::Space | Left::NoBreakSpace);
                (after && word != before).then(|| word.then("\u{a0}:"))
            }
            // The quote brought its space already.
            (Key::Space | Key::NoBreakSpace, _) if before.0.ends_with("\u{ab}\u{a0}") => {
                before.without_last().map(|kept| kept.then("\u{a0}"))
            }
            (Key::Space, _) => before.before_colon().map(|kept| kept.then("\u{a0}: ")),
            (Key::NoBreakSpace, _) => None,
        }
    }

    /// The form of a colon at the end of `before`, once the paragraph ends.
    pub(crate) fn at_break(self, before: Before<'_>) -> Option<Form> {
        let kept = before.before_colon().filter(|_| self == Self::French)?;
        Some(kept.then("\u{a0}:"))
    }

    /// An apostrophe, or a single quote of an English text.
    fn single(self, before: Before<'_>) -> Option<Form> {
        let mut quotes = before.0.chars().rev();
        let open = quotes.find(|c| matches!(c, '\u{2018}' | '\u{2019}')) == Some('\u{2018}');
        let form = match before.left() {
            Left::Address => return None,
            // Feet and minutes.
            Left::Digit if !open => return None,
            Left::Start
            | Left::Space
            | Left::NoBreakSpace
            | Left::Opener
            | Left::Dash
            | Left::OpeningDouble
                if self == Self::English =>
            {
                "\u{2018}"
            }
            _ => "\u{2019}",
        };
        Some(before.then(form))
    }

    fn double(self, before: Before<'_>) -> Option<Form> {
        let open = before.open_quote();
        let english = self == Self::English;
        let opens = match before.left() {
            Left::Start | Left::Opener | Left::OpeningSingle => true,
            Left::Space | Left::NoBreakSpace => english || open == OpenQuote::Closed,
            Left::Dash => open == OpenQuote::Closed,
            Left::Apostrophe => !english && open == OpenQuote::Closed,
            // Inches and seconds.
            Left::Digit if open == OpenQuote::Closed => return None,
            _ => false,
        };
        match (opens, english) {
            (true, true) => Some(before.then("\u{201c}")),
            (true, false) => Some(before.opening()),
            // A straight quote closes a straight one.
            (false, _) if open == OpenQuote::Straight => None,
            (false, true) => Some(before.then("\u{201d}")),
            (false, false) => before.closing(Key::DoubleQuote),
        }
    }
}

impl<'a> Before<'a> {
    pub(crate) const fn new(text: &'a str) -> Self {
        Self(text)
    }

    /// Where the text ends, in the body of its block.
    pub(crate) fn end(self) -> Pos<DocChar> {
        let len: Len<DocChar> = ambre_core::char_len(self.0).as_axis();
        len.as_end()
    }

    /// Where the text ends, in bytes.
    pub(crate) fn end_byte(self) -> Pos<Byte> {
        Pos::from_usize(self.0.len())
    }

    /// The form that puts `text` after this one.
    fn then(self, text: &'static str) -> Form {
        Form {
            from: self.end_byte(),
            text,
        }
    }

    fn without_last(self) -> Option<Self> {
        let mut chars = self.0.chars();
        chars.next_back()?;
        Some(Self(chars.as_str()))
    }

    /// The text with no plain space at its end.
    fn unspaced(self) -> Self {
        Self(self.0.trim_end_matches(' '))
    }

    /// What the next character is typed after.
    fn left(self) -> Left {
        let Some(last) = self.0.chars().next_back() else {
            return Left::Start;
        };
        if matches!(last, WIDE | NARROW) {
            return Left::NoBreakSpace;
        }
        if last.is_whitespace() {
            return Left::Space;
        }
        let word = self.0.split_whitespace().next_back().unwrap_or_default();
        let word = word.trim_start_matches(|c: char| !c.is_alphanumeric());
        if word.contains("://") || word.contains('@') || word.starts_with("www.") {
            return Left::Address;
        }
        match last {
            '(' | '[' | '{' | '/' => Left::Opener,
            ':' | ';' | '!' | '?' => Left::Mark,
            '\u{ab}' => Left::OpeningGuillemet,
            '\u{201c}' => Left::OpeningDouble,
            '\u{2018}' => Left::OpeningSingle,
            '\u{2019}' => Left::Apostrophe,
            '-' | '\u{2010}'..='\u{2014}' => Left::Dash,
            _ if last.is_numeric() => Left::Digit,
            _ => Left::Word,
        }
    }

    /// The double quote the text leaves open. A straight one after a digit
    /// reads as inches while nothing is open.
    fn open_quote(self) -> OpenQuote {
        let mut open = OpenQuote::Closed;
        let mut last = ' ';
        for c in self.0.chars() {
            open = match (c, open) {
                ('\u{201c}' | '\u{ab}', _) => OpenQuote::Formed,
                ('\u{201d}' | '\u{bb}', _) | ('"', OpenQuote::Straight) => OpenQuote::Closed,
                ('"', OpenQuote::Closed) if !last.is_numeric() => OpenQuote::Straight,
                _ => open,
            };
            last = c;
        }
        open
    }

    fn opening(self) -> Form {
        self.then("\u{ab}\u{a0}")
    }

    /// The closing French quote. It takes the plain spaces before it, and
    /// keeps a no-break space the writer typed.
    fn closing(self, key: Key) -> Option<Form> {
        if self.left() == Left::NoBreakSpace {
            let typed = key == Key::ClosingGuillemet;
            return (!typed).then(|| self.then("\u{bb}"));
        }
        Some(self.unspaced().then("\u{a0}\u{bb}"))
    }

    /// What stands before a mark that takes a narrow space, less the plain
    /// spaces typed there. `None` when the mark takes none.
    fn narrowed(self) -> Option<Self> {
        let word = self.unspaced();
        let takes = match word.left() {
            Left::Start | Left::Space | Left::NoBreakSpace => false,
            // A space typed there says that the mark takes one.
            Left::Address | Left::Mark | Left::Opener | Left::OpeningGuillemet => word != self,
            _ => true,
        };
        takes.then_some(word)
    }

    /// The text before a colon typed right after a word, with nothing typed
    /// after the colon.
    fn before_colon(self) -> Option<Self> {
        let word = Self(self.0.strip_suffix(':')?);
        let bare = matches!(
            word.left(),
            Left::Start
                | Left::Space
                | Left::NoBreakSpace
                | Left::Mark
                | Left::Opener
                | Left::OpeningGuillemet
        );
        (!bare).then_some(word)
    }
}

impl Form {
    /// The command that puts the form in `block`, over the end of `text`, which
    /// is the text before the caret. `text` then holds the form.
    pub(crate) fn replace(self, block: BlockId, text: &mut String) -> Typeset {
        let typed = text.split_off(self.from.to_usize().min(text.len()));
        let at = Before::new(text).end();
        text.push_str(self.text);
        Typeset {
            block_id: block,
            at,
            typed,
            form: self.text,
        }
    }
}

/// The unit tests of the `typography` module.
#[cfg(test)]
#[path = "typography_tests.rs"]
mod tests;
