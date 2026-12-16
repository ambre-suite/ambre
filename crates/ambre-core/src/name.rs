//! The longest name a document, a channel, a space or a category takes.
//!
//! One cap for every name a member types, the cap of a display name too. The
//! relay refuses a sealed name past it (`SRV-230`). Every client surface
//! refuses one before it is written or sealed (`SYNC-178`, and the Murmure
//! channels spec). The rule [`Name`] admits only a fitting text.

use crate::{Rule, Validated};

/// The longest name, in characters (`ambre-spec-budgets.md`, section 6).
pub const NAME_MAX_CHARS: usize = 128;

/// What the user reads when a name is refused for its length. Every surface
/// shows the same words.
pub const NAME_TOO_LONG: &str = "A name takes 128 characters at most.";

/// Whether `name` is short enough to be taken.
pub fn name_fits(name: &str) -> bool {
    name.chars().count() <= NAME_MAX_CHARS
}

/// A text refused as a name: past [`NAME_MAX_CHARS`] characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a name is longer than {NAME_MAX_CHARS} characters")]
pub struct NameTooLong;

/// The rule of a name a member typed for a document, a channel, a space or a
/// category: at most [`NAME_MAX_CHARS`] characters, empty allowed. A
/// `Validated<Name>` holds one. It travels as its text, and a read past the
/// cap is refused. A document's name is sealed for the relay, so `Debug`
/// prints the length alone, and a log carries none of the text.
pub enum Name {}

impl Rule for Name {
    type Error = NameTooLong;

    fn admit(text: String) -> Result<String, NameTooLong> {
        if name_fits(&text) {
            Ok(text)
        } else {
            Err(NameTooLong)
        }
    }
}

/// The empty name, which fits the cap.
impl Default for Validated<Name> {
    fn default() -> Self {
        Self::admitted(String::new())
    }
}

/// The name `text` gives once cut to its first [`NAME_MAX_CHARS`]
/// characters. It serves a name composed from other names, which no member
/// typed and which may run past the cap.
#[must_use]
pub fn cut_name_to_fit(text: &str) -> Validated<Name> {
    Validated::admitted(text.chars().take(NAME_MAX_CHARS).collect())
}

/// Whether `name` is the empty name, which a member may leave a document
/// with.
#[must_use]
pub fn name_is_empty(name: &Validated<Name>) -> bool {
    name.as_str().is_empty()
}

/// `name` without its leading and trailing blanks. A trimmed name is never
/// longer, so it always fits the cap.
#[must_use]
pub fn trimmed_name(name: &Validated<Name>) -> Validated<Name> {
    Validated::admitted(name.as_str().trim().to_owned())
}

/// The UTF-8 bytes of `name`, as the plaintext its seal takes. A document's
/// name is sealed for the relay.
#[must_use]
pub fn name_plaintext(name: &Validated<Name>) -> crate::Confidential<crate::Plaintext> {
    crate::Confidential::new(name.as_str().as_bytes().to_vec())
}

/// A text refused as a display name: blank, past [`NAME_MAX_CHARS`]
/// characters once trimmed, or holding a character a reader does not see as
/// written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "a display name is blank, longer than {NAME_MAX_CHARS} characters, or holds a hidden character"
)]
pub struct InvalidDisplayName;

/// Whether `c` shows as it is written. A control or a line break breaks what
/// a reader sees. A mark of writing direction reorders it, and a character
/// of no width hides itself. A name holding one passes for another member or
/// for a message (`SRV-424`, audit `W473`).
fn shows_as_written(c: char) -> bool {
    !c.is_control()
        && !matches!(
            c,
            '\u{061C}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

/// The rule of the name an account shows to other members, as its owner sets
/// it. It is trimmed, never blank, and at most [`NAME_MAX_CHARS`] characters,
/// each shown as written. A
/// `Validated<DisplayName>` holds one. It travels as its text, and a read of
/// one that breaks the rule is refused, the relay's row reads too. `Debug`
/// prints the length alone, so a log carries none of the text.
pub enum DisplayName {}

impl Rule for DisplayName {
    type Error = InvalidDisplayName;

    fn admit(text: String) -> Result<String, InvalidDisplayName> {
        let trimmed = text.trim();
        if trimmed.is_empty() || !name_fits(trimmed) || !trimmed.chars().all(shows_as_written) {
            Err(InvalidDisplayName)
        } else if trimmed.len() == text.len() {
            Ok(text)
        } else {
            Ok(trimmed.to_owned())
        }
    }
}

/// A stored text read as a display name, refused as a parse refuses one.
/// The relay's row reads go through it.
impl TryFrom<String> for Validated<DisplayName> {
    type Error = InvalidDisplayName;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(text)
    }
}

/// The display name `text` gives once trimmed and cut to its first
/// [`NAME_MAX_CHARS`] characters. It serves a name the user did not type
/// here, such as an identity provider's. `None` when only blanks remain.
#[must_use]
pub fn cut_display_name_to_fit(text: &str) -> Option<Validated<DisplayName>> {
    let cut: String = text.trim().chars().take(NAME_MAX_CHARS).collect();
    Validated::parse(cut).ok()
}

/// The short handle a member who carries no usable name shows: the last
/// four bytes of `user` in hex. It always fits the rule.
///
/// The first bytes of a version 7 id are its creation time, so two accounts
/// made in the same minute share them. The last bytes are random.
#[must_use]
pub fn display_handle(user: &crate::Id<crate::id::User>) -> Validated<DisplayName> {
    let handle: String = user
        .as_bytes()
        .iter()
        .rev()
        .take(4)
        .rev()
        .map(|b| format!("{b:02x}"))
        .collect();
    Validated::admitted(handle)
}

/// The label of a member's live cursor on the screen of another member. It
/// is the name the sample carried, then the handle of `user` in parentheses.
/// A sample with no name reads the handle alone.
///
/// The sender writes the name, so the name alone lets Mallory label her
/// cursor "Alice". The handle comes from the `Id<User>` the transport
/// resolved from the signing key, which no sender writes. So two members
/// never read one label, whatever names they choose. The name is cut to
/// leave the handle room, and the label always fits the rule.
#[must_use]
pub fn attributed_label(
    user: &crate::Id<crate::id::User>,
    name: Option<&Validated<DisplayName>>,
) -> Validated<DisplayName> {
    let handle = display_handle(user);
    let Some(name) = name else {
        return handle;
    };
    // The handle, two parentheses and one space.
    let room = NAME_MAX_CHARS.saturating_sub(handle.as_str().chars().count() + 3);
    let cut: String = name.as_str().chars().take(room).collect();
    Validated::admitted(format!("{} ({})", cut.trim_end(), handle.as_str()))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "name_tests.rs"]
mod tests;
