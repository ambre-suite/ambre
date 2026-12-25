//! The paragraph values Prose and Toile share: the alignment, the numberings,
//! the bullets, and the marker a person types to start a list.
//!
//! Each application stores its own list, in the shape its document has. What
//! a person sees is one: the same bullet at a level, the same spelling of a
//! number, the same typed marker.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Count, NarrowCount, Ordinal, OrdinalKind, Refused, Refuses};

/// Where a paragraph's text sits between its margins.
///
/// A stored style carries it as its bare code, and a decoded code outside the
/// four is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub enum TextAlign {
    Left = 0,
    Center = 1,
    Right = 2,
    Justify = 3,
}

impl TextAlign {
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Left,
            1 => Self::Center,
            2 => Self::Right,
            3 => Self::Justify,
            _ => return None,
        })
    }
}

/// A decoded alignment outside the four codes: the marker of its
/// [`Refused<TextAlignCode>`], which echoes the code.
pub enum TextAlignCode {}

impl Refuses for TextAlignCode {
    type Raw = u8;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("InvalidTextAlign");

    fn message(raw: &Self::Raw, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "an alignment is a code of zero to three, not {raw}")
    }
}

impl TryFrom<u8> for TextAlign {
    type Error = Refused<TextAlignCode>;

    fn try_from(code: u8) -> Result<Self, Self::Error> {
        Self::from_code(code).ok_or(Refused::new(code))
    }
}

impl From<TextAlign> for u8 {
    fn from(align: TextAlign) -> Self {
        align.code()
    }
}

/// How far each level of a list moves its text right, in heights of the font.
pub const LIST_STEP: f32 = 1.5;

/// The bullet of an item that sits inside `depth` others. It changes with the
/// level, and the three shapes repeat.
#[must_use]
pub fn bullet_at<K: NarrowCount>(depth: Count<K>) -> char {
    match depth.get() % 3 {
        0 => '\u{2022}',
        1 => '\u{25e6}',
        _ => '\u{25aa}',
    }
}

/// The characters that start a list when a person types them at the start of a
/// plain paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypedMarker {
    /// A hyphen and a space: a bulleted item.
    Hyphen,
    /// An asterisk and a space: a bulleted item too.
    Asterisk,
    /// The number one, a full stop and a space: a numbered item.
    One,
}

impl TypedMarker {
    pub const ALL: [Self; 3] = [Self::Hyphen, Self::Asterisk, Self::One];

    /// What the person types, its space included.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Hyphen => "- ",
            Self::Asterisk => "* ",
            Self::One => "1. ",
        }
    }

    /// The numbering of the item it starts, `None` for a bulleted one.
    #[must_use]
    pub const fn ordered(self) -> Option<OrderedStyle> {
        match self {
            Self::Hyphen | Self::Asterisk => None,
            Self::One => Some(OrderedStyle::Decimal),
        }
    }
}

/// How an ordered item's ordinal is spelled. A clipboard payload carries it
/// as its bare code, and a decoded code outside the five is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub enum OrderedStyle {
    Decimal = 0,
    LowerAlpha = 1,
    UpperAlpha = 2,
    LowerRoman = 3,
    UpperRoman = 4,
}

impl OrderedStyle {
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Decimal,
            1 => Self::LowerAlpha,
            2 => Self::UpperAlpha,
            3 => Self::LowerRoman,
            4 => Self::UpperRoman,
            _ => return None,
        })
    }

    /// `number` in this style, with no text around it.
    #[must_use]
    pub fn spell<K: OrdinalKind>(self, number: Ordinal<K>) -> String {
        self.spell_digits(number.get())
    }

    /// [`spell`](Self::spell), once for the ordinals of every axis.
    fn spell_digits(self, number: u32) -> String {
        match self {
            Self::Decimal => number.to_string(),
            Self::LowerAlpha => alpha(number),
            Self::UpperAlpha => alpha(number).to_uppercase(),
            Self::LowerRoman => roman(number),
            Self::UpperRoman => roman(number).to_uppercase(),
        }
    }
}

/// A decoded ordinal style outside the five codes: the marker of its
/// [`Refused<OrderedStyleCode>`], which echoes the code.
pub enum OrderedStyleCode {}

impl Refuses for OrderedStyleCode {
    type Raw = u8;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("InvalidOrderedStyle");

    fn message(raw: &Self::Raw, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "an ordinal style is a code of zero to four, not {raw}")
    }
}

impl TryFrom<u8> for OrderedStyle {
    type Error = Refused<OrderedStyleCode>;

    fn try_from(code: u8) -> Result<Self, Self::Error> {
        Self::from_code(code).ok_or(Refused::new(code))
    }
}

impl From<OrderedStyle> for u8 {
    fn from(style: OrderedStyle) -> Self {
        style.code()
    }
}

/// `a` to `z`, then `aa`, `ab`, as a spreadsheet names its columns.
fn alpha(mut n: u32) -> String {
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(char::from(b'a' + u8::try_from(n % 26).unwrap_or(0)));
        n /= 26;
    }
    out.iter().rev().collect()
}

/// A roman numeral, in lower case. Past 3999 the number is spelled in
/// digits, as no numeral writes it.
fn roman(mut n: u32) -> String {
    const NUMERALS: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    if n > 3999 {
        return n.to_string();
    }
    let mut out = String::new();
    for (value, numeral) in NUMERALS {
        while n >= value {
            out.push_str(numeral);
            n -= value;
        }
    }
    out
}

#[cfg(test)]
#[path = "paragraph_tests.rs"]
mod tests;
