//! The board as a copy of it carries it (`ambre-spec-duplicate.md`).
//!
//! A board hides nothing it deleted, so the copy reads the board as it is. Its
//! comments and its reactions stay behind: each names its author by an
//! account alone, and the copy may have no such member (`DUP-006`).

use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::hash::HashMap;
use ambre_core::{ContentHash, Validated};
use ambre_crdt::replant::{Moved, Rules, Slot, Travels, replant, texts_under};
use loro::{Container, LoroValue};

use super::ToileState;
use super::names::{ElementKey, Root};

/// What changes in a board that is copied.
struct Copied<'a> {
    pictures: &'a HashMap<Validated<ContentHash>, Validated<ContentHash>>,
}

impl Copied<'_> {
    /// The address the picture at `address` took in the copy.
    fn moved(&self, address: &str) -> Option<String> {
        let address = Validated::<ContentHash>::parse(address).ok()?;
        Some(self.pictures.get(&address)?.as_str().to_owned())
    }
}

impl Rules for Copied<'_> {
    fn key(&self, at: Slot<'_>) -> Option<String> {
        (at.root == Root::Media.as_str())
            .then(|| self.moved(at.key))
            .flatten()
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
            && let Some(copy) = self.moved(address.as_str())
        {
            return Some(copy.into());
        }
        Some(value)
    }

    fn container(&self, at: Slot<'_>, _: &Container) -> Travels {
        let left = [
            FoundationRoot::Peers.as_str(),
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
    /// The state a copy of this board reads, or `None` when this build cannot
    /// read the board back.
    #[must_use]
    pub fn for_copy(&self) -> Option<Self> {
        let mut state = Self::new();
        state.import_snapshot(&self.export_snapshot()).ok()?;
        Some(state)
    }

    /// The address of each picture the board shows, in one order.
    #[must_use]
    pub fn picture_addresses(&self) -> Vec<Validated<ContentHash>> {
        texts_under(&self.doc, ElementKey::Hash.as_str())
            .iter()
            .filter_map(|text| Validated::<ContentHash>::parse(text.as_str()).ok())
            .collect()
    }

    /// Write this board into the new one `copy`, under its session. `pictures`
    /// names the address each picture took in `copy`.
    ///
    /// # Errors
    /// Loro's refusal of a write. The caller drops `copy`.
    pub fn write_copy(
        &self,
        copy: &mut Self,
        pictures: &HashMap<Validated<ContentHash>, Validated<ContentHash>>,
    ) -> loro::LoroResult<()> {
        replant(&self.doc, &copy.doc, &Copied { pictures })?;
        copy.doc.commit();
        Ok(())
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "duplicate_tests.rs"]
mod tests;
