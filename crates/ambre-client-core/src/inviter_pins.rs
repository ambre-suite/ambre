//! The inviter pins of the account (`ambre-spec-membership.md`, `SYNC-432`).
//! Each one names whom a shared document stands on. The settings document
//! carries them to every device of the user.
//!
//! A pin the log of an open proved is one entry of the shell section. Its key
//! is a frozen prefix, then the hyphenated identifier of the document. So two
//! devices that open two documents apart keep both pins (`SETTINGS-004`).

use ambre_core::id::{Document, Id};
use ambre_core::{Count, FixedBytes, InviterPin, NarrowCount, SettingKeys, StaticKey};

use crate::settings::{SettingWord, SettingsSection};

/// The section that holds the pins.
pub const INVITER_SECTION: SettingsSection = SettingsSection::Shell;

/// The frozen prefix of the key of each pin. No static key of the shell
/// section starts with it.
pub const INVITER_PREFIX: StaticKey<SettingKeys> = StaticKey::new("inviter.");

/// The inviter pins of an account.
pub enum AccountInviters {}

impl NarrowCount for AccountInviters {
    const NAME: StaticKey<ambre_core::DebugNames> = StaticKey::new("AccountInviterCount");
}

/// The most pins the settings document holds (`SYNC-434`).
pub const MAX_ACCOUNT_INVITERS: Count<AccountInviters> = Count::new(500);

/// The key the pin of `document_id` takes.
#[must_use]
pub fn key_of(document_id: Id<Document>) -> String {
    format!("{}{}", INVITER_PREFIX.as_str(), document_id.to_hyphenated())
}

/// The document a key names, `None` for a key of another setting.
#[must_use]
pub fn document_of(key: &str) -> Option<Id<Document>> {
    Id::<Document>::parse_str(key.strip_prefix(INVITER_PREFIX.as_str())?).ok()
}

/// The word the settings document stores for `pin`.
#[must_use]
pub fn word_of(pin: &FixedBytes<InviterPin>) -> SettingWord {
    SettingWord::new(pin.to_hex())
}

/// The pin a stored word spells, `None` for a word that is none.
#[must_use]
pub fn pin_of(word: &SettingWord) -> Option<FixedBytes<InviterPin>> {
    FixedBytes::from_hex(word.as_str()).ok()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "inviter_pins_tests.rs"]
mod tests;
