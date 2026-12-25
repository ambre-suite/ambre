//! The document as a copy of it carries it (`ambre-spec-duplicate.md`).
//!
//! A copy carries what a reader sees now. So the state it is read from is a
//! second one, which no view shows. What ended sessions hid leaves it first,
//! and so does the review no reader shows.

use ambre_core::crdt::CrdtName as _;
use ambre_core::hash::HashMap;
use ambre_core::id::{Id, Suggestion, User};
use ambre_core::{ContentHash, FixedBytes, Validated};
use ambre_crdt::replant::{Moved, Rules, Slot, Travels, replant, texts_under};
use loro::{Container, LoroValue};

use super::ProseState;
use super::document::{self, AnnotKey, AttrKey, ReplyKey, comment, suggest, xref};

/// What changes in a Prose document that is copied for `reader`.
struct Copied<'a> {
    reader: Id<User>,
    pictures: &'a HashMap<Validated<ContentHash>, Validated<ContentHash>>,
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
            && let Some(copy) = Validated::<ContentHash>::parse(text.as_str())
                .ok()
                .and_then(|address| self.pictures.get(&address))
        {
            return Some(copy.as_str().into());
        }
        if at.key == crate::message::mark::MarkRoot::CrossRef.as_str()
            && let Some((target, kind)) = xref::decode(text)
        {
            // A reference to a deleted block keeps its target, and reads as
            // broken in the copy as it does in the source.
            let target = moved.get(&target).unwrap_or(target);
            return Some(xref::encode(target, &kind).as_str().into());
        }
        Some(value)
    }

    fn container(&self, at: Slot<'_>, child: &Container) -> Travels {
        if at.root == ambre_core::crdt::FoundationRoot::Peers.as_str() {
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

impl ProseState {
    /// The state a copy of this document reads, or `None` when this build
    /// cannot read the document back. This one is left as it is.
    #[must_use]
    pub fn for_copy(&self) -> Option<Self> {
        let mut state = Self::new()?;
        state.import_snapshot(&self.export_snapshot()).ok()?;
        state.signers = self.signers.clone();
        // This session signs its own operations, and no delta names it here.
        state
            .signers
            .admit(self.peer, self.my_user_id, FixedBytes::from_array([0; 16]));
        drop(state.sweep_hidden());
        state.drop_unbound();
        state.doc.commit();
        Some(state)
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
        texts_under(&self.doc, AttrKey::ContentHash.as_str())
            .iter()
            .filter_map(|text| Validated::<ContentHash>::parse(text.as_str()).ok())
            .collect()
    }

    /// Write this document into the new one `copy`, under its session, for
    /// `reader`. `pictures` names the address each picture took in `copy`.
    ///
    /// # Errors
    /// Loro's refusal of a write. The caller drops `copy`.
    pub fn write_copy(
        &self,
        copy: &mut Self,
        reader: Id<User>,
        pictures: &HashMap<Validated<ContentHash>, Validated<ContentHash>>,
    ) -> loro::LoroResult<()> {
        replant(&self.doc, &copy.doc, &Copied { reader, pictures })?;
        copy.doc.commit();
        Ok(())
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "duplicate_tests.rs"]
mod tests;
