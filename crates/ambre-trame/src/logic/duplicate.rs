//! The workbook as a copy of it carries it (`ambre-spec-duplicate.md`).
//!
//! A copy carries what a reader sees now. So the state it is read from is a
//! second one, which no view shows. The lines ended sessions hid leave it
//! first, and so do the replies no reader shows.

use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::id::{Id, User};
use ambre_crdt::authored::Signers;
use ambre_crdt::replant::{Moved, Rules, Slot, Travels, replant};
use loro::{Container, LoroDoc, LoroValue, ValueOrContainer};

use super::TrameState;
use super::document::schema::{ReplyKey, SheetContainer, SheetRoot};

/// What changes in a workbook that is copied for `reader`.
struct Copied {
    reader: Id<User>,
}

impl Rules for Copied {
    fn value(&self, at: Slot<'_>, value: LoroValue, _: &Moved) -> Option<LoroValue> {
        // Every document writes the version it is under on its own.
        if at.root == FoundationRoot::Meta.as_str()
            && at.key == ambre_core::schema::MetaKey::SchemaVersion.as_str()
        {
            return None;
        }
        // The copier wrote every operation, so a reply binds to nobody else.
        // The name of its first author stays (`DUP-004`).
        let in_comments =
            || SheetContainer::parse(at.root).is_some_and(|(root, _)| root == SheetRoot::Comments);
        if at.key == ReplyKey::User.as_str() && in_comments() {
            return Some(self.reader.to_string().into());
        }
        Some(value)
    }

    fn container(&self, at: Slot<'_>, _: &Container) -> Travels {
        if at.root == FoundationRoot::Peers.as_str() {
            Travels::Stays
        } else {
            Travels::Goes
        }
    }
}

impl TrameState {
    /// Take out of this state what no reader shows, before a copy reads it.
    /// `signers` binds the review, since a snapshot names no signer. The state
    /// is a second one of its workbook, and nothing of it is sent.
    pub fn clean_for_copy(&mut self, signers: Signers) {
        self.signers = signers;
        self.start_sweep();
        while self.has_pending_work() {
            drop(self.resume());
        }
        if let Err(e) = self.drop_unbound_replies() {
            tracing::warn!("Trame: a reply no reader shows stays in a copy: {e}");
        }
        self.doc.commit();
    }

    /// Take out each reply that binds to no user. No reader shows one, and a
    /// copy would sign it (`DUP-005`).
    fn drop_unbound_replies(&self) -> loro::LoroResult<()> {
        for sheet in &self.sheets_by_idx {
            let threads = self.comments_root(sheet);
            for key in threads.keys() {
                let Some(ValueOrContainer::Container(Container::Map(thread))) = threads.get(&key)
                else {
                    continue;
                };
                let Some(list) = super::comments::replies_of(&ambre_crdt::Fields::new(thread))
                else {
                    continue;
                };
                for at in (0..list.len()).rev() {
                    let bound = match list.get(at) {
                        Some(ValueOrContainer::Container(Container::Map(reply))) => {
                            super::comments::bound_user(
                                &ambre_crdt::Fields::new(reply),
                                &self.binder(),
                            )
                        }
                        _ => None,
                    };
                    if bound.is_none() {
                        list.delete(at, 1)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Write this workbook into the new one `copy`, under its session, for
    /// `reader`. The caller commits.
    ///
    /// # Errors
    /// Loro's refusal of a write. The caller drops `copy`.
    pub fn write_copy(&self, copy: &LoroDoc, reader: Id<User>) -> loro::LoroResult<()> {
        replant(&self.doc, copy, &Copied { reader })
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "duplicate_tests.rs"]
mod tests;
