//! The document as a copy of it carries it (`ambre-spec-duplicate.md`).
//!
//! A copy carries what a reader sees now. So the state it is read from is a
//! second one, which no view shows. What ended sessions hid leaves it first,
//! and so does the review no reader shows.

use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::id::{Id, Suggestion, User};
use ambre_core::{ContentHash, Validated};
use ambre_crdt::authored::Signers;
use ambre_crdt::replant::{Moved, Pictures, Rules, Slot, Travels, pictures_under, replant};
use loro::{Container, LoroDoc, LoroValue};

use super::ProseState;
use super::outcome::{block_id, tree_id};
use crate::message::CrossRefTarget;

use super::document::{self, AnnotKey, AttrKey, ReplyKey, comment, suggest, xref};

/// What changes in a Prose document that is copied for `reader`.
struct Copied<'a> {
    reader: Id<User>,
    pictures: &'a Pictures,
}

impl Rules for Copied<'_> {
    fn value(&self, at: Slot<'_>, value: LoroValue, moved: &Moved) -> Option<LoroValue> {
        // Every document writes the version it is under on its own.
        if at.root == document::Root::Meta.as_str()
            && at.key == ambre_core::schema::MetaKey::SchemaVersion.as_str()
        {
            return None;
        }
        // The copier wrote every operation, so the review binds to nobody
        // else. The name of its first author stays (`DUP-004`).
        if at.root == document::Root::Annots.as_str()
            && (at.key == ReplyKey::User.as_str() || at.key == AnnotKey::User.as_str())
        {
            return Some(self.reader.to_string().into());
        }
        let LoroValue::String(text) = &value else {
            return Some(value);
        };
        if at.key == AttrKey::ContentHash.as_str()
            && let Some(copy) = self.pictures.get(text)
        {
            return Some(copy.as_str().into());
        }
        if at.key == crate::message::mark::MarkRoot::CrossRef.as_str() {
            return Some(reference(text, moved).unwrap_or(value));
        }
        Some(value)
    }

    fn container(&self, at: Slot<'_>, child: &Container) -> Travels {
        // The versions name the history of the source, and the copy starts its
        // own (`DUP-002`).
        let foundation = [FoundationRoot::Peers, FoundationRoot::Versions];
        if foundation.iter().any(|root| at.root == root.as_str()) {
            return Travels::Stays;
        }
        match child {
            // A deleted style waits for the undo of the session that deleted
            // it, and the copy has no history to undo.
            Container::Map(style)
                if at.root == document::Root::Styles.as_str()
                    && style.get(document::StyleKey::Gone.as_str()).is_some() =>
            {
                Travels::Stays
            }
            _ => Travels::Goes,
        }
    }
}

/// The cross reference `text` holds, aimed at the block that stands for its
/// target. A reference to a deleted block keeps its target, and reads as
/// broken on both sides. A note keeps its identity.
pub(super) fn reference(text: &str, moved: &Moved) -> Option<LoroValue> {
    let (target, kind) = xref::decode(text)?;
    let target = match target {
        CrossRefTarget::Block(block) => {
            CrossRefTarget::Block(moved.get(&tree_id(block)).map_or(block, block_id))
        }
        CrossRefTarget::Note(note) => CrossRefTarget::Note(note),
    };
    Some(xref::encode(target, &kind).as_str().into())
}

impl ProseState {
    /// Take out of this state what no reader shows, before a copy reads it.
    /// `signers` binds the review, since a snapshot names no signer. The state
    /// is a second one of its document, and nothing of it is sent.
    pub fn clean_for_copy(&mut self, signers: Signers) {
        self.signers = signers;
        drop(self.sweep_hidden());
        self.drop_unbound();
        self.doc.commit();
    }

    /// Take out each reply and each suggestion that binds to no user. No
    /// reader shows one, and a copy would sign it (`DUP-005`).
    fn drop_unbound(&self) {
        let refused = self
            .drop_unbound_replies()
            .and(self.drop_unbound_suggestions());
        if let Err(e) = refused {
            tracing::warn!("Prose: an entry no reader shows stays in a copy: {e}");
        }
    }

    fn drop_unbound_replies(&self) -> loro::LoroResult<()> {
        for id in comment::all(&self.doc, &self.roots) {
            let Some(list) = comment::entry(&self.doc, &self.roots, &id)
                .as_ref()
                .and_then(comment::replies_of)
            else {
                continue;
            };
            let unbound: Vec<usize> = comment::reply_slots(&list)
                .into_iter()
                .filter(|slot| {
                    comment::reply_at(&list, *slot)
                        .is_none_or(|reply| comment::reply_author(&reply, &self.binder()).is_none())
                })
                .map(ambre_core::index::Pos::to_usize)
                .collect();
            for at in unbound.into_iter().rev() {
                list.delete(at, 1)?;
            }
        }
        Ok(())
    }

    fn drop_unbound_suggestions(&self) -> loro::LoroResult<()> {
        let Some(annots) = document::annots_read(&self.doc, &self.roots) else {
            return Ok(());
        };
        let unbound: Vec<String> = annots
            .keys()
            .filter(|key| {
                Id::<Suggestion>::parse_str(key)
                    .ok()
                    .and_then(|id| suggest::entry(&self.doc, &self.roots, &id))
                    .is_some_and(|entry| suggest::owner(&entry, &self.binder()).is_none())
            })
            .map(|key| key.to_string())
            .collect();
        unbound.iter().try_for_each(|key| annots.delete(key))
    }

    /// The address of each picture the document shows, in one order.
    #[must_use]
    pub fn picture_addresses(&self) -> Vec<Validated<ContentHash>> {
        pictures_under(&self.doc, AttrKey::ContentHash.as_str())
    }

    /// Write this document into the new one `copy`, under its session, for
    /// `reader`. `pictures` names the address each picture took in `copy`.
    /// The caller commits.
    ///
    /// # Errors
    /// Loro's refusal of a write. The caller drops `copy`.
    pub fn write_copy(
        &self,
        copy: &LoroDoc,
        reader: Id<User>,
        pictures: &Pictures,
    ) -> loro::LoroResult<()> {
        replant(&self.doc, copy, &Copied { reader, pictures })
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "duplicate_tests.rs"]
mod tests;
