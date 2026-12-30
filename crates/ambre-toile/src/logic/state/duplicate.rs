//! The board as a copy of it carries it (`ambre-spec-duplicate.md`).
//!
//! A board hides nothing it deleted, so the copy reads the board as it is. Its
//! comments and its reactions stay behind: each names its author by an
//! account alone, and the copy may have no such member (`DUP-006`).

use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::{ContentHash, Validated};
use ambre_crdt::replant::{Moved, Pictures, Rules, Slot, Travels, pictures_under, replant};
use loro::{Container, LoroDoc, LoroValue};

use super::ToileState;
use super::names::{ElementKey, Root};

/// What changes in a board that is copied.
struct Copied<'a> {
    pictures: &'a Pictures,
}

impl Rules for Copied<'_> {
    fn key(&self, at: Slot<'_>) -> Option<String> {
        if at.root != Root::Media.as_str() {
            return None;
        }
        self.pictures
            .get(at.key)
            .map(|copy| copy.as_str().to_owned())
    }

    fn value(&self, at: Slot<'_>, value: LoroValue, _: &Moved) -> Option<LoroValue> {
        // Every document writes the version it is under on its own.
        if at.root == FoundationRoot::Meta.as_str()
            && at.key == ambre_core::schema::MetaKey::SchemaVersion.as_str()
        {
            return None;
        }
        if at.root == Root::Elements.as_str()
            && at.key == ElementKey::Hash.as_str()
            && let LoroValue::String(address) = &value
            && let Some(copy) = self.pictures.get(address)
        {
            return Some(copy.as_str().into());
        }
        Some(value)
    }

    fn container(&self, at: Slot<'_>, _: &Container) -> Travels {
        let left = [
            FoundationRoot::Peers.as_str(),
            FoundationRoot::Versions.as_str(),
            Root::Comments.as_str(),
            Root::Reactions.as_str(),
        ];
        if left.contains(&at.root) {
            Travels::Stays
        } else {
            Travels::Goes
        }
    }
}

impl ToileState {
    /// The address of each picture the board shows, in one order.
    #[must_use]
    pub fn picture_addresses(&self) -> Vec<Validated<ContentHash>> {
        pictures_under(&self.doc, ElementKey::Hash.as_str())
    }

    /// Write this board into the new one `copy`, under its session. `pictures`
    /// names the address each picture took in `copy`. The caller commits.
    ///
    /// # Errors
    /// Loro's refusal of a write. The caller drops `copy`.
    pub fn write_copy(&self, copy: &LoroDoc, pictures: &Pictures) -> loro::LoroResult<()> {
        replant(&self.doc, copy, &Copied { pictures })
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "duplicate_tests.rs"]
mod tests;
