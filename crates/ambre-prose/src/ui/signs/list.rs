//! The groups of the special characters, their names and the search
//! (`features/ambre-spec-prose-special-characters.md section 3`).
//!
//! The source spells each sign by its code, since the tree is printable
//! ASCII. The faces the application ships draw every one of them alike on
//! each machine (`PROSE-FEAT-536`).

use ambre_client_core::Sign;
use ambre_commands::TitleWords;

use super::{arrows, letters, marks, maths, money, punctuation};

/// A sign of the list, with the name a user reads and searches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamedSign {
    pub sign: Sign,
    pub name: TitleWords,
}

/// A table of signs. A character that is no sign does not compile.
macro_rules! named {
    ($($sign:literal => $name:expr,)+) => {
        &[$(
            const {
                match ambre_client_core::Sign::new($sign) {
                    Some(sign) => $crate::ui::signs::list::NamedSign { sign, name: $name },
                    None => panic!("the table holds a character that is no sign"),
                }
            },
        )+]
    };
}
pub(super) use named;

/// The groups of the list, in the order of their tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignGroup {
    Punctuation,
    Money,
    Maths,
    Arrows,
    Letters,
    Marks,
}

impl SignGroup {
    pub const ALL: [Self; 6] = [
        Self::Punctuation,
        Self::Money,
        Self::Maths,
        Self::Arrows,
        Self::Letters,
        Self::Marks,
    ];

    /// The signs of the group, in the order the picker shows them.
    #[must_use]
    pub const fn signs(self) -> &'static [NamedSign] {
        match self {
            Self::Punctuation => punctuation::SIGNS,
            Self::Money => money::SIGNS,
            Self::Maths => maths::SIGNS,
            Self::Arrows => arrows::SIGNS,
            Self::Letters => letters::SIGNS,
            Self::Marks => marks::SIGNS,
        }
    }
}

/// Every sign of the list.
pub fn all() -> impl Iterator<Item = &'static NamedSign> {
    SignGroup::ALL
        .into_iter()
        .flat_map(|group| group.signs().iter())
}

/// The name of `sign` in the language of the page, or its code for a sign the
/// list does not hold.
#[must_use]
pub fn name_of(sign: Sign) -> String {
    all().find(|named| named.sign == sign).map_or_else(
        || code_of(sign),
        |named| ambre_commands::shown(&named.name).to_owned(),
    )
}

/// The code of `sign`, as `U+00B0`.
#[must_use]
pub fn code_of(sign: Sign) -> String {
    format!("U+{:04X}", u32::from(sign.get()))
}

/// The signs `query` finds, in the order of the list. The one its code names
/// comes first, then each one whose name holds every word of it. A letter
/// finds its accented forms.
#[must_use]
pub fn search(query: &str) -> Vec<Sign> {
    let words: Vec<String> = query.split_whitespace().map(plain).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let coded = Sign::of_code(query);
    let named = all()
        .filter(|named| {
            let name = plain(ambre_commands::shown(&named.name));
            words.iter().all(|word| name.contains(word.as_str()))
        })
        .map(|named| named.sign)
        .filter(|sign| Some(*sign) != coded);
    coded.into_iter().chain(named).collect()
}

/// `text` in lower case with no accent, and with a straight apostrophe.
fn plain(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            '\u{e0}'..='\u{e5}' => 'a',
            '\u{e7}' => 'c',
            '\u{e8}'..='\u{eb}' => 'e',
            '\u{ec}'..='\u{ef}' => 'i',
            '\u{f2}'..='\u{f6}' => 'o',
            '\u{f9}'..='\u{fc}' => 'u',
            '\u{2019}' => '\'',
            other => other,
        })
        .collect()
}

/// The unit tests of the list.
#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
