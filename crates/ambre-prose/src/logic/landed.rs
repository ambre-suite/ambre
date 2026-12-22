//! The review a `.ambre` file brings into a new document
//! (`ambre-spec-docfile.md section 4`, `DOCFILE-024`).
//!
//! A file lands under a new document identifier, and a registry entry is
//! signed over the identifier of its own document. So no reply and no
//! suggestion of the file resolves to its writer, and none would be shown
//! (`AUTHOR-039`). The user who opens the file writes them again, as a Word
//! import does (`PROSE-IO-079`). Each keeps the name the file gives it, and
//! binds to that user.

use ambre_core::crdt::{CommitOrigin, CrdtName as _};
use ambre_core::id::{Id, Suggestion};
use ambre_core::index::Pos;
use loro::{LoroList, LoroMap, LoroText};

use super::ProseState;
use crate::logic::document::comment::{self, ReplySlot};
use crate::logic::document::{self, AnnotKey, Fields, ReplyKey, suggest};

impl ProseState {
    /// Write again, under this session, each reply and each suggestion that
    /// binds to no user. For a document that lands from a file alone: in a
    /// shared document, such an entry is a forgery and stays hidden.
    ///
    /// The writes are no gesture, so no undo takes them back. They leave the
    /// document as the rest of the file does, so no delta carries them.
    pub fn claim_landed_review(&mut self) {
        if self.my_user_id.is_none() {
            return;
        }
        if let Err(e) = self.claim_replies().and_then(|()| self.claim_suggestions()) {
            tracing::warn!("Prose: the review of an opened file was not claimed: {e}");
        }
        self.doc
            .commit_with(loro::CommitOptions::new().origin(CommitOrigin::Load.as_str()));
        self.last_exported_vv = self.doc.oplog_vv();
    }

    fn claim_replies(&self) -> Result<(), document::WriteError> {
        for id in comment::all(&self.doc, &self.roots) {
            let Some(list) = comment::entry(&self.doc, &self.roots, &id)
                .as_ref()
                .and_then(comment::replies_of)
            else {
                continue;
            };
            for slot in comment::reply_slots(&list) {
                let Some(reply) = comment::reply_at(&list, slot) else {
                    continue;
                };
                if comment::reply_author(&reply, &self.binder()).is_none() {
                    self.claim_reply(&list, slot, &reply)?;
                }
            }
        }
        Ok(())
    }

    /// Put a copy of `reply` at its own place. A reply with no identity is
    /// left as it is: no reader lists it.
    fn claim_reply(
        &self,
        list: &LoroList,
        slot: Pos<ReplySlot>,
        reply: &Fields<ReplyKey>,
    ) -> Result<(), document::WriteError> {
        let user = self.my_user_id.ok_or(document::WriteError::NoIdentity)?;
        let Some(id) = document::read_string(reply, ReplyKey::Id) else {
            return Ok(());
        };
        let author = document::read_string(reply, ReplyKey::Author).unwrap_or_default();
        let created = document::read_i64(reply, ReplyKey::Created).unwrap_or(0);
        let text = match reply.get(ReplyKey::Text) {
            Some(loro::ValueOrContainer::Container(loro::Container::Text(text))) => {
                text.to_string()
            }
            _ => String::new(),
        };
        let at = slot.to_usize();
        let copy = list
            .insert_container(at, LoroMap::new())
            .map(Fields::<ReplyKey>::new)?;
        copy.insert(ReplyKey::Id, id)?;
        copy.insert(ReplyKey::Author, author)?;
        copy.insert(ReplyKey::User, user.to_string())?;
        copy.insert(ReplyKey::Created, created)?;
        copy.insert_container(ReplyKey::Text, LoroText::new())?
            .insert(0, &text)?;
        // The copy pushed the original one place down.
        list.delete(at.saturating_add(1), 1)?;
        Ok(())
    }

    fn claim_suggestions(&self) -> Result<(), document::WriteError> {
        let user = self.my_user_id.ok_or(document::WriteError::NoIdentity)?;
        let Some(annots) = document::annots_read(&self.doc, &self.roots) else {
            return Ok(());
        };
        let ids: Vec<Id<Suggestion>> = annots
            .keys()
            .filter_map(|key| Id::<Suggestion>::parse_str(&key).ok())
            .collect();
        for id in ids {
            let Some(entry) = suggest::entry(&self.doc, &self.roots, &id) else {
                continue;
            };
            if suggest::owner(&entry, &self.binder()).is_some() {
                continue;
            }
            let author = document::read_string(&entry, AnnotKey::Author).unwrap_or_default();
            let copy = annots
                .insert_container(&id.to_hyphenated(), LoroMap::new())
                .map(Fields::<AnnotKey>::new)?;
            copy.insert(AnnotKey::Kind, document::AnnotKind::Suggestion.as_str())?;
            copy.insert(AnnotKey::Author, author)?;
            copy.insert(AnnotKey::User, user.to_string())?;
        }
        Ok(())
    }
}

/// The unit tests of the `landed` module.
#[cfg(test)]
#[path = "landed_tests.rs"]
mod tests;
