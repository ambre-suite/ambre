//! A special character a user inserts, and the last ones they used
//! (`4-Prose/features/ambre-spec-prose-special-characters.md`,
//! `ambre-spec-user-settings.md`, `SETTINGS-085`).

use crate::settings::{SettingValue, SettingWord};

/// One character a document takes as a sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "char")]
pub struct Sign(char);

/// A character that is no sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("this character is no sign a document takes")]
pub struct NotASign;

impl Sign {
    /// The sign `c`, or `None` for a character no text should hold.
    ///
    /// Such a character hides in the text or changes how it reads: a control,
    /// a line separator, a direction mark. An object mark, a private character
    /// and one Unicode never assigns are refused too.
    #[must_use]
    pub const fn new(c: char) -> Option<Self> {
        let code = c as u32;
        let private = matches!(code, 0xE000..=0xF8FF | 0xF_0000..=0x10_FFFF);
        let unassigned = matches!(code, 0xFDD0..=0xFDEF) || code & 0xFFFE == 0xFFFE;
        let marks = matches!(code, 0x2028 | 0x2029 | 0xFFF9..=0xFFFC);
        if c.is_control()
            || crate::export_file::is_deceptive_character(c)
            || private
            || unassigned
            || marks
        {
            return None;
        }
        Some(Self(c))
    }

    /// The sign a code names, as `00B0`, `U+00B0` or `u+b0` do. A bare code
    /// takes four to six digits, so a short word is no code.
    #[must_use]
    pub fn of_code(text: &str) -> Option<Self> {
        let text = text.trim();
        let marked = text
            .get(..2)
            .filter(|start| start.eq_ignore_ascii_case("u+"))
            .and_then(|_| text.get(2..));
        let digits = marked.unwrap_or(text);
        let shortest = if marked.is_some() { 2 } else { 4 };
        if !(shortest..=6).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return None;
        }
        let code = u32::from_str_radix(digits, 16).ok()?;
        char::from_u32(code).and_then(Self::new)
    }

    /// The character.
    #[must_use]
    pub const fn get(self) -> char {
        self.0
    }
}

impl TryFrom<char> for Sign {
    type Error = NotASign;

    fn try_from(c: char) -> Result<Self, NotASign> {
        Self::new(c).ok_or(NotASign)
    }
}

/// How many signs [`LastSigns`] keeps.
const KEPT: usize = 16;

/// The last sixteen signs a user inserted, the latest first (`SETTINGS-085`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LastSigns([Option<Sign>; KEPT]);

impl LastSigns {
    /// These signs, `sign` now the latest.
    #[must_use]
    pub fn using(self, sign: Sign) -> Self {
        let kept = self.iter().filter(|held| *held != sign);
        std::iter::once(sign).chain(kept).collect()
    }

    /// These signs, then the ones of `earlier` they do not hold.
    #[must_use]
    pub fn over(self, earlier: Self) -> Self {
        let kept = earlier.iter().filter(|sign| !self.0.contains(&Some(*sign)));
        self.iter().chain(kept).collect()
    }

    /// The signs, the latest first.
    pub fn iter(self) -> impl Iterator<Item = Sign> {
        self.0.into_iter().flatten()
    }
}

impl FromIterator<Sign> for LastSigns {
    fn from_iter<I: IntoIterator<Item = Sign>>(signs: I) -> Self {
        let mut signs = signs.into_iter();
        Self(std::array::from_fn(|_| signs.next()))
    }
}

impl SettingValue for LastSigns {
    /// The characters one after the other, the latest first.
    fn to_word(&self) -> SettingWord {
        SettingWord::new(self.iter().map(Sign::get).collect::<String>())
    }

    /// A character that is no sign, and one the word already gave, are left
    /// out.
    fn from_word(word: &SettingWord) -> Option<Self> {
        let mut read = Vec::with_capacity(KEPT);
        for sign in word.as_str().chars().filter_map(Sign::new) {
            if !read.contains(&sign) {
                read.push(sign);
            }
        }
        Some(read.into_iter().collect())
    }
}

/// The unit tests of a sign.
#[cfg(test)]
#[path = "signs_tests.rs"]
mod tests;
